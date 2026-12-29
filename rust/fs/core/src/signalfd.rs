//! `do_signalfd4()` (fs/signalfd.c:267) over the
//! fs-core tables. The `signalfd_ctx` registry
//! carries the sanitized mask; `i_private` tags
//! the file's ctx. Signal delivery semantics are
//! recorded absences (creation / mask update).

use super::dentry::DentryTable;
use super::fcntl::O_CLOEXEC;
use super::fdtable::FdTable;
use super::inode::InodeTable;
use super::mount::Path;
use super::open::{FileTable, O_NONBLOCK, O_RDWR};
use super::{
    EBADF, EINVAL, ENOMEM, FMODE_CAN_READ, FMODE_CAN_WRITE, FMODE_NOWAIT, FMODE_READ, FMODE_WRITE,
    NIL, S_IFCHR,
};

/// `SIGKILL` / `SIGSTOP` (uapi/asm-generic/signal.h).
pub const SIGKILL: u32 = 9;
pub const SIGSTOP: u32 = 19;
/// `SFD_CLOEXEC` / `SFD_NONBLOCK` alias the `O_*`
/// constants (uapi/linux/signalfd.h).
pub const SFD_CLOEXEC: u32 = O_CLOEXEC;
pub const SFD_NONBLOCK: u32 = O_NONBLOCK;

/// `sigmask(sig)`: the set bit for a signal in
/// the kernel `sigset_t` layout (bit `sig - 1`).
pub const fn sigmask(sig: u32) -> u64 {
    1u64 << (sig - 1)
}

/// The `signalfd_fops` operations index (the
/// `f_op` identity check in `do_signalfd4`).
pub const SIGNALFD_FOPS: u32 = 1;

/// `struct signalfd_ctx` value model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SignalfdCtx {
    /// The sanitized mask (KILL / STOP cleared).
    pub sigmask: u64,
    pub allocated: bool,
}

/// The signalfd context registry.
#[derive(Clone, Debug)]
pub struct SignalfdTable {
    pub ctxs: [Option<SignalfdCtx>; 64],
}

impl Default for SignalfdTable {
    fn default() -> Self {
        SignalfdTable {
            ctxs: core::array::from_fn(|_| None),
        }
    }
}

impl SignalfdTable {
    pub fn alloc(&mut self, sigmask: u64) -> Result<usize, i32> {
        for (i, slot) in self.ctxs.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(SignalfdCtx {
                    sigmask,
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

/// `sigdelsetmask(mask, sigmask(SIGKILL) |
/// sigmask(SIGSTOP))` (fs/signalfd.c:276): clear
/// the uncatchable signals from the request.
pub fn sanitize_sigmask(mask: u64) -> u64 {
    mask & !(sigmask(SIGKILL) | sigmask(SIGSTOP))
}

#[derive(Default)]
struct SignalfdCreation {
    ctx: Option<usize>,
    inode: Option<usize>,
    dentry: Option<usize>,
    file: Option<usize>,
    fd: Option<usize>,
    fd_installed: bool,
}

fn release_signalfd_fd(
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
            "signalfd cleanup after {error}: fd/file mismatch"
        );
        fds.fds[fd] = None;
    } else {
        assert!(
            fds.put_unused_fd(fd),
            "signalfd cleanup after {error}: fd release failed"
        );
    }
}

impl SignalfdCreation {
    fn new(ctx: usize) -> Self {
        Self {
            ctx: Some(ctx),
            ..Default::default()
        }
    }

    /// Undo a failed creation in the pinned `FD_ADD` cleanup order.
    fn cleanup(
        self,
        fds: &mut FdTable,
        dentries: &mut DentryTable,
        inodes: &mut InodeTable,
        files: &mut FileTable,
        ctxs: &mut SignalfdTable,
        error: i32,
    ) {
        if let Some(fd) = self.fd {
            release_signalfd_fd(fds, fd, self.file, self.fd_installed, error);
        }
        if let Some(file) = self.file {
            assert!(
                files.fput(file),
                "signalfd cleanup after {error}: file fput failed"
            );
        }
        if let Some(dentry) = self.dentry {
            assert!(
                dentries.dput(dentry),
                "signalfd cleanup after {error}: dentry dput failed"
            );
        }
        if let Some(inode) = self.inode {
            assert!(
                inodes.iput(inode),
                "signalfd cleanup after {error}: inode iput failed"
            );
        }
        if let Some(ctx) = self.ctx {
            assert!(
                ctxs.free(ctx),
                "signalfd cleanup after {error}: context free failed"
            );
        }
    }
}

/// `do_signalfd4()` (fs/signalfd.c:267): flag
/// mask, mask sanitization, then either a new
/// fd (`ufd == -1`) or a mask update on the
/// existing signalfd.
#[allow(clippy::too_many_arguments)] // the pinned do_signalfd4 context
pub fn do_signalfd4(
    fds: &mut FdTable,
    files: &mut FileTable,
    dentries: &mut DentryTable,
    inodes: &mut InodeTable,
    ctxs: &mut SignalfdTable,
    ufd: i32,
    mask: u64,
    flags: u32,
) -> Result<i32, i32> {
    if flags & !(SFD_CLOEXEC | SFD_NONBLOCK) != 0 {
        return Err(-EINVAL);
    }
    let mask = sanitize_sigmask(mask);
    if ufd == -1 {
        let ctx = ctxs.alloc(mask)?;
        let mut created = SignalfdCreation::new(ctx);
        let result = (|| -> Result<i32, i32> {
            // FD_ADD reserves the fd before evaluating the anonymous file
            // allocation. Earlier failures must release the context as well.
            let fd = fds.alloc_fd(0)?;
            created.fd = Some(fd);
            let ino = inodes.new_inode(0)?;
            created.inode = Some(ino);
            {
                let o = inodes.get_mut(ino).unwrap();
                o.i_mode = S_IFCHR | 0o600;
                o.i_private = ctx as u64;
                o.i_fop = SIGNALFD_FOPS;
            }
            let d = dentries.d_alloc_pseudo(b"[signalfd]")?;
            created.dentry = Some(d);
            dentries.d_instantiate(d, ino);
            let file_flags = O_RDWR | (flags & O_NONBLOCK);
            let f = files.alloc_anon_file(file_flags)?;
            created.file = Some(f);
            {
                let f = files.get_mut(f).unwrap();
                f.f_path = Path {
                    mnt: NIL,
                    dentry: d,
                };
                f.f_mode =
                    FMODE_READ | FMODE_WRITE | FMODE_CAN_READ | FMODE_CAN_WRITE | FMODE_NOWAIT;
            }
            fds.install(fd, f, flags & O_CLOEXEC != 0)?;
            created.fd_installed = true;
            Ok(fd as i32)
        })();
        match result {
            Ok(fd) => Ok(fd),
            Err(error) => {
                created.cleanup(fds, dentries, inodes, files, ctxs, error);
                Err(error)
            }
        }
    } else {
        let Some(entry) = fds.get(ufd as usize) else {
            return Err(-EBADF);
        };
        let Some(f) = files.get(entry.file) else {
            return Err(-EBADF);
        };
        let Some(d) = dentries.get(f.f_path.dentry) else {
            return Err(-EINVAL);
        };
        let Some(inode) = inodes.get(d.d_inode) else {
            return Err(-EINVAL);
        };
        // A non-signalfd fd: -EINVAL (the f_op check).
        if inode.i_fop != SIGNALFD_FOPS || inode.i_private >= ctxs.ctxs.len() as u64 {
            return Err(-EINVAL);
        }
        let idx = inode.i_private as usize;
        if ctxs.ctxs[idx].is_none() {
            return Err(-EINVAL);
        }
        ctxs.ctxs[idx].as_mut().unwrap().sigmask = mask;
        Ok(ufd)
    }
}
