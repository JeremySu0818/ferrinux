//! `__do_pipe_flags()` / `do_pipe_flags()` /
//! `do_pipe2()` (fs/pipe.c:1065, 1100, 1115) and
//! `create_pipe_files()` (fs/pipe.c:1009) on the
//! fs-core tables. Both ends share one FIFO
//! inode (the `pipe_inode_info` readers/writers
//! bookkeeping is a recorded absence); the
//! `O_NOTIFICATION_PIPE` watch-queue init is a
//! recorded absence as well.

use super::dentry::DentryTable;
use super::fcntl::O_CLOEXEC;
use super::fdtable::FdTable;
use super::inode::InodeTable;
use super::mount::Path;
use super::open::{FileTable, O_DIRECT, O_EXCL, O_NONBLOCK, O_RDONLY, O_WRONLY};
use super::{
    EINVAL, ENFILE, FMODE_CAN_READ, FMODE_CAN_WRITE, FMODE_NONOTIFY_PERM, FMODE_NOWAIT, FMODE_READ,
    FMODE_WRITE, NIL, S_IFIFO,
};

/// `O_NOTIFICATION_PIPE` (uapi/linux/watch_queue.h):
/// aliases `O_EXCL` as a pipe2 flag.
pub const O_NOTIFICATION_PIPE: u32 = O_EXCL;

/// `create_pipe_files()` (fs/pipe.c:1009): one
/// shared FIFO inode, a write end (`O_WRONLY`)
/// and a read end (`O_RDONLY`), both carrying
/// `O_NONBLOCK` / `O_DIRECT` from `flags` and
/// `FMODE_NOWAIT` / `FMODE_NONOTIFY_PERM`.
#[derive(Default)]
struct PipeCreation {
    read_file: Option<usize>,
    write_file: Option<usize>,
    dentry: Option<usize>,
    inode: Option<usize>,
    fdr: Option<usize>,
    fdw: Option<usize>,
    read_installed: bool,
    write_installed: bool,
}

fn release_fd(fds: &mut FdTable, fd: usize, file: usize, installed: bool, error: i32, which: &str) {
    if installed {
        assert!(
            fds.get(fd).is_some_and(|entry| entry.file == file),
            "pipe cleanup after {error}: {which} fd/file mismatch"
        );
        fds.fds[fd] = None;
    } else {
        assert!(
            fds.put_unused_fd(fd),
            "pipe cleanup after {error}: {which} fd release failed"
        );
    }
}

impl PipeCreation {
    fn cleanup(
        self,
        fds: &mut FdTable,
        dentries: &mut DentryTable,
        inodes: &mut InodeTable,
        files: &mut FileTable,
        error: i32,
    ) {
        if let Some(fd) = self.fdr {
            let file = self.read_file.expect("read fd without file");
            release_fd(fds, fd, file, self.read_installed, error, "read");
        }
        if let Some(fd) = self.fdw {
            let file = self.write_file.expect("write fd without file");
            release_fd(fds, fd, file, self.write_installed, error, "write");
        }
        if let Some(file) = self.read_file {
            assert!(
                files.fput(file),
                "pipe cleanup after {error}: read fput failed"
            );
        }
        if let Some(file) = self.write_file {
            assert!(
                files.fput(file),
                "pipe cleanup after {error}: write fput failed"
            );
        }
        if let Some(dentry) = self.dentry {
            assert!(
                dentries.dput(dentry),
                "pipe cleanup after {error}: dentry dput failed"
            );
        }
        if let Some(inode) = self.inode {
            assert!(
                inodes.iput(inode),
                "pipe cleanup after {error}: inode iput failed"
            );
        }
    }
}

fn create_pipe_files(
    fds: &mut FdTable,
    dentries: &mut DentryTable,
    inodes: &mut InodeTable,
    files: &mut FileTable,
    flags: u32,
) -> Result<PipeCreation, i32> {
    let mut created = PipeCreation::default();
    let result = (|| -> Result<(), i32> {
        let ino = inodes.new_inode(0).map_err(|_| -ENFILE)?;
        created.inode = Some(ino);
        {
            let o = inodes.get_mut(ino).unwrap();
            o.i_mode = S_IFIFO | 0o600;
        }
        // alloc_file_pseudo uses a lookup-less pseudo-dentry. Keeping that
        // identity is required for dput to release it at zero count.
        let d = dentries.d_alloc_pseudo(b"")?;
        created.dentry = Some(d);
        dentries.d_instantiate(d, ino);
        let path = Path {
            mnt: NIL,
            dentry: d,
        };
        let write_flags = O_WRONLY | (flags & (O_NONBLOCK | O_DIRECT));
        let read_flags = O_RDONLY | (flags & O_NONBLOCK);
        let w = files.alloc_empty_file(write_flags)?;
        created.write_file = Some(w);
        {
            let f = files.get_mut(w).unwrap();
            f.f_path = path;
            f.f_mode = FMODE_WRITE | FMODE_CAN_WRITE | FMODE_NOWAIT | FMODE_NONOTIFY_PERM;
        }
        let r = files.alloc_empty_file(read_flags)?;
        created.read_file = Some(r);
        {
            let f = files.get_mut(r).unwrap();
            f.f_path = path;
            f.f_mode = FMODE_READ | FMODE_CAN_READ | FMODE_NOWAIT | FMODE_NONOTIFY_PERM;
        }
        Ok(())
    })();
    if let Err(error) = result {
        created.cleanup(fds, dentries, inodes, files, error);
        return Err(error);
    }
    Ok(created)
}

/// `__do_pipe_flags()` (fs/pipe.c:1065): the flag
/// mask, the pipe files, then two `alloc_fd`s.
/// Returns `(read_fd, write_fd)`.
pub fn do_pipe_flags(
    fds: &mut FdTable,
    dentries: &mut DentryTable,
    inodes: &mut InodeTable,
    files: &mut FileTable,
    flags: u32,
) -> Result<[usize; 2], i32> {
    if flags & !(O_CLOEXEC | O_NONBLOCK | O_DIRECT | O_NOTIFICATION_PIPE) != 0 {
        return Err(-EINVAL);
    }
    let mut created = create_pipe_files(fds, dentries, inodes, files, flags)?;
    let result = (|| -> Result<[usize; 2], i32> {
        let fdr = fds.alloc_fd(0)?;
        created.fdr = Some(fdr);
        let fdw = fds.alloc_fd(0)?;
        created.fdw = Some(fdw);
        let cloexec = flags & O_CLOEXEC != 0;
        fds.install(fdr, created.read_file.expect("read file missing"), cloexec)?;
        created.read_installed = true;
        fds.install(
            fdw,
            created.write_file.expect("write file missing"),
            cloexec,
        )?;
        created.write_installed = true;
        Ok([fdr, fdw])
    })();
    match result {
        Ok(fds) => Ok(fds),
        Err(error) => {
            created.cleanup(fds, dentries, inodes, files, error);
            Err(error)
        }
    }
}
