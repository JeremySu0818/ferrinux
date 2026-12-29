//! `timerfd_create` (fs/timerfd.c:424) over the
//! fs-core tables. The `timerfd_ctx` registry
//! carries the clock id and flags; arming /
//! expiry semantics are recorded absences
//! (creation only).

use super::dentry::DentryTable;
use super::fcntl::O_CLOEXEC;
use super::fdtable::FdTable;
use super::inode::InodeTable;
use super::mount::Path;
use super::open::{FileTable, O_NONBLOCK, O_RDWR};
use super::permission::Cred;
use super::{
    EINVAL, ENOMEM, EPERM, FMODE_CAN_READ, FMODE_CAN_WRITE, FMODE_NOWAIT, FMODE_READ, FMODE_WRITE,
    NIL, S_IFCHR,
};

/// `CLOCK_*` (uapi/linux/time.h).
pub const CLOCK_REALTIME: i32 = 0;
pub const CLOCK_MONOTONIC: i32 = 1;
pub const CLOCK_BOOTTIME: i32 = 7;
pub const CLOCK_REALTIME_ALARM: i32 = 8;
pub const CLOCK_BOOTTIME_ALARM: i32 = 9;
/// `CAP_WAKE_ALARM` (include/uapi/linux/capability.h).
pub const CAP_WAKE_ALARM: u32 = 35;
/// `TFD_CLOEXEC` / `TFD_NONBLOCK` alias the `O_*`
/// constants (uapi/linux/timerfd.h).
pub const TFD_CLOEXEC: u32 = O_CLOEXEC;
pub const TFD_NONBLOCK: u32 = O_NONBLOCK;
/// `TFD_SHARED_FCNTL_FLAGS` / `TFD_CREATE_FLAGS`
/// (include/linux/timerfd.h).
pub const TFD_SHARED_FCNTL_FLAGS: u32 = O_CLOEXEC | O_NONBLOCK;
pub const TFD_CREATE_FLAGS: u32 = TFD_SHARED_FCNTL_FLAGS;

/// `struct timerfd_ctx` value model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimerfdCtx {
    pub clockid: i32,
    pub flags: u32,
    pub allocated: bool,
}

/// The timerfd context registry.
#[derive(Clone, Debug)]
pub struct TimerfdTable {
    pub ctxs: [Option<TimerfdCtx>; 64],
}

impl Default for TimerfdTable {
    fn default() -> Self {
        TimerfdTable {
            ctxs: core::array::from_fn(|_| None),
        }
    }
}

impl TimerfdTable {
    pub fn alloc(&mut self, clockid: i32, flags: u32) -> Result<usize, i32> {
        for (i, slot) in self.ctxs.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(TimerfdCtx {
                    clockid,
                    flags,
                    allocated: true,
                });
                return Ok(i);
            }
        }
        Err(-ENOMEM)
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
struct TimerfdCreation {
    ctx: Option<usize>,
    inode: Option<usize>,
    dentry: Option<usize>,
    file: Option<usize>,
    fd: Option<usize>,
    fd_installed: bool,
}

fn release_timerfd_fd(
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
            "timerfd cleanup after {error}: fd/file mismatch"
        );
        fds.fds[fd] = None;
    } else {
        assert!(
            fds.put_unused_fd(fd),
            "timerfd cleanup after {error}: fd release failed"
        );
    }
}

impl TimerfdCreation {
    fn new(ctx: usize) -> Self {
        Self {
            ctx: Some(ctx),
            ..Default::default()
        }
    }

    /// Undo a failed creation in the pinned `FD_ADD` cleanup order. Every
    /// handle was allocated under these exclusive table borrows, so a failed
    /// cleanup is a model invariant violation rather than a new errno path.
    fn cleanup(
        self,
        fds: &mut FdTable,
        dentries: &mut DentryTable,
        inodes: &mut InodeTable,
        files: &mut FileTable,
        ctxs: &mut TimerfdTable,
        error: i32,
    ) {
        if let Some(fd) = self.fd {
            release_timerfd_fd(fds, fd, self.file, self.fd_installed, error);
        }
        if let Some(file) = self.file {
            assert!(
                files.fput(file),
                "timerfd cleanup after {error}: file fput failed"
            );
        }
        if let Some(dentry) = self.dentry {
            assert!(
                dentries.dput(dentry),
                "timerfd cleanup after {error}: dentry dput failed"
            );
        }
        if let Some(inode) = self.inode {
            assert!(
                inodes.iput(inode),
                "timerfd cleanup after {error}: inode iput failed"
            );
        }
        if let Some(ctx) = self.ctx {
            assert!(
                ctxs.free(ctx),
                "timerfd cleanup after {error}: context free failed"
            );
        }
    }
}

/// `timerfd_create` (fs/timerfd.c:424): the flag
/// mask and clock-id set, the alarm `CAP_WAKE_ALARM`
/// gate, then a `O_RDWR` file over an anon inode.
#[allow(clippy::too_many_arguments)] // the pinned timerfd_create context
pub fn timerfd_create(
    cred: &Cred,
    fds: &mut FdTable,
    dentries: &mut DentryTable,
    inodes: &mut InodeTable,
    files: &mut FileTable,
    ctxs: &mut TimerfdTable,
    clockid: i32,
    flags: u32,
) -> Result<usize, i32> {
    if flags & !TFD_CREATE_FLAGS != 0 {
        return Err(-EINVAL);
    }
    if !matches!(
        clockid,
        CLOCK_MONOTONIC
            | CLOCK_REALTIME
            | CLOCK_REALTIME_ALARM
            | CLOCK_BOOTTIME
            | CLOCK_BOOTTIME_ALARM
    ) {
        return Err(-EINVAL);
    }
    if (clockid == CLOCK_REALTIME_ALARM || clockid == CLOCK_BOOTTIME_ALARM)
        && !cred.has_cap(CAP_WAKE_ALARM)
    {
        return Err(-EPERM);
    }
    let ctx = ctxs.alloc(clockid, flags)?;
    let mut created = TimerfdCreation::new(ctx);
    let result = (|| -> Result<usize, i32> {
        // FD_ADD reserves the fd before evaluating the anonymous inode/file
        // allocation. A failure here must not create any of those objects.
        let fd = fds.alloc_fd(0)?;
        created.fd = Some(fd);
        let ino = inodes.new_inode(0)?;
        created.inode = Some(ino);
        {
            let o = inodes.get_mut(ino).unwrap();
            o.i_mode = S_IFCHR | 0o600;
        }
        let d = dentries.d_alloc_pseudo(b"[timerfd]")?;
        created.dentry = Some(d);
        dentries.d_instantiate(d, ino);
        let file_flags = O_RDWR | (flags & TFD_SHARED_FCNTL_FLAGS);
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
