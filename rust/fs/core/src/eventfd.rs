//! `do_eventfd()` (fs/eventfd.c:379) over the
//! fs-core tables. The `eventfd_ctx` registry
//! carries the counter and the `eventfd_ida`
//! identity; read/write/poll semantics are
//! recorded absences (creation only).

use super::dentry::DentryTable;
use super::fcntl::O_CLOEXEC;
use super::fdtable::FdTable;
use super::inode::InodeTable;
use super::mount::Path;
use super::open::{FileTable, O_NONBLOCK, O_RDWR};
use super::{
    EINVAL, ENOMEM, FMODE_CAN_READ, FMODE_CAN_WRITE, FMODE_NOWAIT, FMODE_READ, FMODE_WRITE, NIL,
    S_IFCHR,
};

/// `EFD_SEMAPHORE` (uapi/linux/eventfd.h).
pub const EFD_SEMAPHORE: u32 = 1 << 0;
/// `EFD_CLOEXEC` / `EFD_NONBLOCK` alias the `O_*`
/// constants (uapi/linux/eventfd.h).
pub const EFD_CLOEXEC: u32 = O_CLOEXEC;
pub const EFD_NONBLOCK: u32 = O_NONBLOCK;
/// `EFD_FLAGS_SET` (include/linux/eventfd.h).
pub const EFD_FLAGS_SET: u32 = EFD_SEMAPHORE | O_CLOEXEC | O_NONBLOCK;
/// `EFD_SHARED_FCNTL_FLAGS` (include/linux/eventfd.h).
pub const EFD_SHARED_FCNTL_FLAGS: u32 = O_CLOEXEC | O_NONBLOCK;

/// `struct eventfd_ctx` value model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventfdCtx {
    pub count: u64,
    pub flags: u32,
    /// `eventfd_ida` identity.
    pub id: u32,
    pub allocated: bool,
}

/// The eventfd context registry.
#[derive(Clone, Debug)]
pub struct EventfdTable {
    pub ctxs: [Option<EventfdCtx>; 64],
    /// The `eventfd_ida` counter.
    pub next_id: u32,
}

impl Default for EventfdTable {
    fn default() -> Self {
        EventfdTable {
            ctxs: core::array::from_fn(|_| None),
            next_id: 0,
        }
    }
}

impl EventfdTable {
    /// Allocate an unpublished context slot. The IDA identity is assigned
    /// separately after file preparation, as in the pinned operation.
    pub fn alloc(&mut self, count: u64, flags: u32) -> Result<usize, i32> {
        for (i, slot) in self.ctxs.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(EventfdCtx {
                    count,
                    flags,
                    id: u32::MAX,
                    allocated: true,
                });
                return Ok(i);
            }
        }
        Err(-ENOMEM)
    }

    /// Assign the next IDA identity after the anonymous file exists.
    fn assign_id(&mut self, handle: usize) {
        let ctx = self.ctxs[handle].as_mut().expect("eventfd context missing");
        assert_eq!(ctx.id, u32::MAX, "eventfd ID assigned twice");
        ctx.id = self.next_id;
        self.next_id += 1;
    }

    /// Release a context that has not been retained by a published file.
    pub fn free(&mut self, handle: usize) -> bool {
        if self
            .ctxs
            .get(handle)
            .is_some_and(|ctx| ctx.as_ref().is_some_and(|ctx| ctx.allocated))
        {
            self.ctxs[handle] = None;
            true
        } else {
            false
        }
    }
}

#[derive(Default)]
struct EventfdCreation {
    ctx: Option<usize>,
    inode: Option<usize>,
    dentry: Option<usize>,
    file: Option<usize>,
    fd: Option<usize>,
    fd_installed: bool,
}

fn release_eventfd_fd(
    fds: &mut FdTable,
    fd: usize,
    file: Option<usize>,
    installed: bool,
    error: i32,
) {
    if installed {
        let file = file.expect("installed fd without file");
        assert!(
            fds.get(fd).is_some_and(|entry| entry.file == file),
            "eventfd cleanup after {error}: fd/file mismatch"
        );
        fds.fds[fd] = None;
    } else {
        assert!(
            fds.put_unused_fd(fd),
            "eventfd cleanup after {error}: fd release failed"
        );
    }
}

impl EventfdCreation {
    fn new(ctx: usize) -> Self {
        Self {
            ctx: Some(ctx),
            ..Default::default()
        }
    }

    /// Undo a failed creation in the pinned `FD_PREPARE` cleanup order.
    fn cleanup(
        self,
        fds: &mut FdTable,
        dentries: &mut DentryTable,
        inodes: &mut InodeTable,
        files: &mut FileTable,
        ctxs: &mut EventfdTable,
        error: i32,
    ) {
        if let Some(fd) = self.fd {
            release_eventfd_fd(fds, fd, self.file, self.fd_installed, error);
        }
        if let Some(file) = self.file {
            assert!(
                files.fput(file),
                "eventfd cleanup after {error}: file fput failed"
            );
        }
        if let Some(dentry) = self.dentry {
            assert!(
                dentries.dput(dentry),
                "eventfd cleanup after {error}: dentry dput failed"
            );
        }
        if let Some(inode) = self.inode {
            assert!(
                inodes.iput(inode),
                "eventfd cleanup after {error}: inode iput failed"
            );
        }
        if let Some(ctx) = self.ctx {
            assert!(
                ctxs.free(ctx),
                "eventfd cleanup after {error}: context free failed"
            );
        }
    }
}

/// `do_eventfd()` (fs/eventfd.c:379): flag mask,
/// ctx allocation, a `O_RDWR` file over an anon
/// inode, and one fd with the cloexec flag.
#[allow(clippy::too_many_arguments)] // the pinned do_eventfd context
pub fn do_eventfd(
    fds: &mut FdTable,
    dentries: &mut DentryTable,
    inodes: &mut InodeTable,
    files: &mut FileTable,
    ctxs: &mut EventfdTable,
    count: u64,
    flags: u32,
) -> Result<usize, i32> {
    if flags & !EFD_FLAGS_SET != 0 {
        return Err(-EINVAL);
    }
    let ctx = ctxs.alloc(count, flags)?;
    let mut created = EventfdCreation::new(ctx);
    let result = (|| -> Result<usize, i32> {
        // FD_PREPARE reserves the fd before evaluating the anonymous file
        // allocation. Earlier failures must not consume an IDA identity.
        let fd = fds.alloc_fd(0)?;
        created.fd = Some(fd);
        let ino = inodes.new_inode(0)?;
        created.inode = Some(ino);
        {
            let o = inodes.get_mut(ino).unwrap();
            o.i_mode = S_IFCHR | 0o600;
        }
        let d = dentries.d_alloc_pseudo(b"[eventfd]")?;
        created.dentry = Some(d);
        dentries.d_instantiate(d, ino);
        let file_flags = (flags & EFD_SHARED_FCNTL_FLAGS) | O_RDWR;
        let f = files.alloc_anon_file(file_flags)?;
        created.file = Some(f);
        {
            let f = files.get_mut(f).unwrap();
            f.f_path = Path {
                mnt: NIL,
                dentry: d,
            };
            f.f_mode = FMODE_READ | FMODE_WRITE | FMODE_CAN_READ | FMODE_CAN_WRITE | FMODE_NOWAIT;
        }
        // The pin assigns ctx->id after file preparation and before publication.
        ctxs.assign_id(ctx);
        fds.install(fd, f, flags & O_CLOEXEC != 0)?;
        created.fd_installed = true;
        Ok(fd)
    })();
    match result {
        Ok(fd) => Ok(fd),
        Err(error) => {
            created.cleanup(fds, dentries, inodes, files, ctxs, error);
            Err(error)
        }
    }
}
