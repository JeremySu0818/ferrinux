//! `do_epoll_create()` (fs/eventpoll.c:2509) over
//! the fs-core tables. The `struct eventpoll`
//! registry is a placeholder for the watch-list
//! state; add/remove/wait semantics are recorded
//! absences (creation only).

use super::dentry::DentryTable;
use super::fcntl::O_CLOEXEC;
use super::fdtable::FdTable;
use super::inode::InodeTable;
use super::mount::Path;
use super::open::{FileTable, O_RDWR};
use super::{
    EINVAL, ENOMEM, FMODE_CAN_READ, FMODE_CAN_WRITE, FMODE_READ, FMODE_WRITE, NIL, S_IFCHR,
};

/// `EPOLL_CLOEXEC` (uapi/linux/eventpoll.h).
pub const EPOLL_CLOEXEC: u32 = O_CLOEXEC;

/// The `eventpoll_fops` operations index (the
/// `is_file_epoll` identity check).
pub const EPOLL_FOPS: u32 = 2;

/// `struct epitem` watch entry: the watched file
/// and the requested event mask / data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    pub file: usize,
    pub events: u32,
    pub data: u64,
    pub allocated: bool,
}

/// `struct eventpoll` value model.
#[derive(Clone, Debug)]
pub struct Eventpoll {
    pub allocated: bool,
    /// The interest list (the `epitems` RB tree
    /// in table form).
    pub watches: [Option<Watch>; 16],
}

impl Default for Eventpoll {
    fn default() -> Self {
        Eventpoll {
            allocated: false,
            watches: core::array::from_fn(|_| None),
        }
    }
}

/// The eventpoll registry.
#[derive(Clone, Debug)]
pub struct EpollTable {
    pub eps: [Option<Eventpoll>; 64],
}

impl Default for EpollTable {
    fn default() -> Self {
        EpollTable {
            eps: core::array::from_fn(|_| None),
        }
    }
}

impl EpollTable {
    /// `ep_alloc()` (fs/eventpoll.c).
    pub fn alloc(&mut self) -> Result<usize, i32> {
        for (i, slot) in self.eps.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(Eventpoll {
                    allocated: true,
                    ..Default::default()
                });
                return Ok(i);
            }
        }
        Err(-ENOMEM)
    }
}

/// The allocations owned by one `do_epoll_create` attempt.  The guard is
/// consumed only on an error; successful publication transfers the fd and
/// file to their tables and leaves the epoll alive.
struct EpollCreation {
    ep: usize,
    fd: Option<usize>,
    fd_installed: bool,
    inode: Option<usize>,
    dentry: Option<usize>,
    file: Option<usize>,
}

impl EpollCreation {
    fn new(ep: usize) -> Self {
        Self {
            ep,
            fd: None,
            fd_installed: false,
            inode: None,
            dentry: None,
            file: None,
        }
    }

    /// Undo a failed creation in the pinned cleanup order.  Every handle was
    /// allocated under these exclusive table borrows, so a failed cleanup is
    /// a model invariant violation, not a recoverable allocation error.
    fn cleanup(
        self,
        fds: &mut FdTable,
        dentries: &mut DentryTable,
        inodes: &mut InodeTable,
        files: &mut FileTable,
        eps: &mut EpollTable,
        original: i32,
    ) {
        if let Some(fd) = self.fd {
            if self.fd_installed {
                let file = self.file.expect("installed fd without file");
                assert!(
                    fds.get(fd).is_some_and(|entry| entry.file == file),
                    "do_epoll_create rollback after {original}: installed fd/file mismatch"
                );
                fds.fds[fd] = None;
            } else {
                assert!(
                    fds.put_unused_fd(fd),
                    "do_epoll_create rollback after {original}: reserved fd cleanup failed"
                );
            }
        }
        if let Some(file) = self.file {
            assert!(
                files.fput(file),
                "do_epoll_create rollback after {original}: file fput failed"
            );
        }
        if let Some(dentry) = self.dentry {
            assert!(
                dentries.dput(dentry),
                "do_epoll_create rollback after {original}: dentry dput failed"
            );
        }
        if let Some(inode) = self.inode {
            assert!(
                inodes.iput(inode),
                "do_epoll_create rollback after {original}: inode iput failed"
            );
        }
        assert!(
            eps.eps[self.ep].take().is_some(),
            "do_epoll_create rollback after {original}: epoll slot missing"
        );
    }
}

/// `do_epoll_create()` (fs/eventpoll.c:2509): only
/// `EPOLL_CLOEXEC` may be set; an `O_RDWR` file
/// over an anon inode.  `FD_PREPARE` reserves the fd before creating the
/// file, and every error releases the partial allocation chain.
#[allow(clippy::too_many_arguments)] // the pinned do_epoll_create context
pub fn do_epoll_create(
    fds: &mut FdTable,
    dentries: &mut DentryTable,
    inodes: &mut InodeTable,
    files: &mut FileTable,
    eps: &mut EpollTable,
    flags: u32,
) -> Result<usize, i32> {
    if flags & !EPOLL_CLOEXEC != 0 {
        return Err(-EINVAL);
    }
    let ep = eps.alloc()?;
    let mut created = EpollCreation::new(ep);
    let result = (|| -> Result<usize, i32> {
        // FD_PREPARE: get_unused_fd_flags precedes anon_inode_getfile.
        let fd = fds.alloc_fd(0)?;
        created.fd = Some(fd);

        let ino = inodes.new_inode(0)?;
        created.inode = Some(ino);
        {
            let o = inodes.get_mut(ino).unwrap();
            o.i_mode = S_IFCHR | 0o600;
            o.i_private = ep as u64;
        }
        let d = dentries.d_alloc_pseudo(b"[eventpoll]")?;
        created.dentry = Some(d);
        dentries.d_instantiate(d, ino);
        let file_flags = O_RDWR | (flags & O_CLOEXEC);
        let f = files.alloc_empty_file(file_flags)?;
        created.file = Some(f);
        {
            let f = files.get_mut(f).unwrap();
            f.f_path = Path {
                mnt: NIL,
                dentry: d,
            };
            f.f_mode = FMODE_READ | FMODE_WRITE | FMODE_CAN_READ | FMODE_CAN_WRITE;
            f.f_op = EPOLL_FOPS;
            f.can_poll = true;
        }
        fds.install(fd, f, flags & O_CLOEXEC != 0)?;
        created.fd_installed = true;
        Ok(fd)
    })();
    match result {
        Ok(fd) => Ok(fd),
        Err(error) => {
            created.cleanup(fds, dentries, inodes, files, eps, error);
            Err(error)
        }
    }
}

/// `epoll_create()` (fs/eventpoll.c:2545): the
/// legacy size argument must be positive, then
/// `do_epoll_create(0)`.
#[allow(clippy::too_many_arguments)] // the pinned epoll_create context
pub fn epoll_create(
    fds: &mut FdTable,
    dentries: &mut DentryTable,
    inodes: &mut InodeTable,
    files: &mut FileTable,
    eps: &mut EpollTable,
    size: i32,
) -> Result<usize, i32> {
    if size <= 0 {
        return Err(-EINVAL);
    }
    do_epoll_create(fds, dentries, inodes, files, eps, 0)
}
