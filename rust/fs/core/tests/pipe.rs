//! `do_pipe_flags` host cells (fs/pipe.c:1065).

use fs_core::dentry::DentryTable;
use fs_core::fcntl::O_CLOEXEC;
use fs_core::fdtable::FdTable;
use fs_core::inode::InodeTable;
use fs_core::open::{FileTable, O_DIRECT, O_NONBLOCK, O_RDONLY, O_WRONLY};
use fs_core::pipe::*;
use fs_core::*;

#[test]
fn pipe_flags_and_ends() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    let [r, w] = do_pipe_flags(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        O_CLOEXEC | O_NONBLOCK | O_DIRECT,
    )
    .unwrap();
    assert_eq!((r, w), (0, 1));
    assert!(fds.get(r).unwrap().cloexec);
    assert!(fds.get(w).unwrap().cloexec);
    let rf = fds.get(r).unwrap().file;
    let wf = fds.get(w).unwrap().file;
    // Both ends share one FIFO inode.
    assert_eq!(
        dentries
            .get(files.get(rf).unwrap().f_path.dentry)
            .unwrap()
            .d_inode,
        dentries
            .get(files.get(wf).unwrap().f_path.dentry)
            .unwrap()
            .d_inode
    );
    assert_eq!(
        inodes
            .get(
                dentries
                    .get(files.get(rf).unwrap().f_path.dentry)
                    .unwrap()
                    .d_inode
            )
            .unwrap()
            .i_mode
            & S_IFMT,
        S_IFIFO
    );
    // Read end: O_RDONLY|O_NONBLOCK; write end:
    // O_WRONLY|O_NONBLOCK|O_DIRECT.
    assert_eq!(files.get(rf).unwrap().f_flags, O_RDONLY | O_NONBLOCK);
    assert_eq!(
        files.get(wf).unwrap().f_flags,
        O_WRONLY | O_NONBLOCK | O_DIRECT
    );
    assert_eq!(files.get(rf).unwrap().f_mode & FMODE_READ, FMODE_READ);
    assert_eq!(files.get(wf).unwrap().f_mode & FMODE_WRITE, FMODE_WRITE);
    // A second pipe takes the next fds.
    let [r2, w2] = do_pipe_flags(&mut fds, &mut dentries, &mut inodes, &mut files, 0).unwrap();
    assert_eq!((r2, w2), (2, 3));
    assert!(!fds.get(r2).unwrap().cloexec);
}

#[test]
fn pipe_flag_gate() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    // Unknown flag: -EINVAL.
    assert_eq!(
        do_pipe_flags(&mut fds, &mut dentries, &mut inodes, &mut files, 0x100),
        Err(-22)
    );
    // O_NOTIFICATION_PIPE (== O_EXCL) is accepted.
    assert!(do_pipe_flags(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        O_NOTIFICATION_PIPE
    )
    .is_ok());
}

#[test]
fn pipe_fd_allocation_failure_releases_and_retries() {
    for nofile in [0, 1] {
        let mut fds = FdTable {
            nofile,
            ..Default::default()
        };
        let mut dentries = DentryTable::default();
        let mut inodes = InodeTable::default();
        let mut files = FileTable::default();

        // The first and second fd allocation failures have different pinned
        // unwind paths, but both must release the complete pipe allocation.
        assert_eq!(
            do_pipe_flags(&mut fds, &mut dentries, &mut inodes, &mut files, 0),
            Err(-EMFILE)
        );
        assert!(fds.fds.iter().all(|slot| slot.is_none()));
        assert!(files.files.iter().all(|slot| slot.is_none()));
        assert!(inodes.inodes.iter().all(|slot| slot.is_none()));
        assert!(dentries.dentries.iter().all(|slot| slot.is_none()));

        // Repair the limit and retry: no stale pipe, inode, dentry, or fd
        // identity may survive the failed attempt.
        fds.nofile = MAX_FDS as u32;
        let [r, w] = do_pipe_flags(&mut fds, &mut dentries, &mut inodes, &mut files, 0).unwrap();
        assert_eq!((r, w), (0, 1));
        assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 2);
        assert_eq!(
            inodes.inodes.iter().filter(|slot| slot.is_some()).count(),
            1
        );
        assert_eq!(
            dentries
                .dentries
                .iter()
                .filter(|slot| slot.is_some())
                .count(),
            1
        );
    }
}

fn create_pipe(
    fds: &mut FdTable,
    dentries: &mut DentryTable,
    inodes: &mut InodeTable,
    files: &mut FileTable,
) -> Result<[usize; 2], i32> {
    do_pipe_flags(fds, dentries, inodes, files, 0)
}

#[test]
fn pipe_dentry_failure_propagates_enomem_and_retries() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    for slot in &mut dentries.dentries {
        *slot = Some(fs_core::dentry::Dentry::default());
    }
    assert_eq!(
        create_pipe(&mut fds, &mut dentries, &mut inodes, &mut files),
        Err(-fs_core::ENOMEM)
    );
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(files.files.iter().all(|slot| slot.is_none()));
    assert!(inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(dentries
        .dentries
        .iter()
        .all(|slot| slot.as_ref().is_none_or(|dentry| !dentry.allocated)));

    dentries.dentries[0] = None;
    let [r, w] = create_pipe(&mut fds, &mut dentries, &mut inodes, &mut files).unwrap();
    assert_eq!((r, w), (0, 1));
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 2);
    assert_eq!(
        inodes
            .inodes
            .iter()
            .filter(|slot| slot.as_ref().is_some_and(|inode| inode.allocated))
            .count(),
        1
    );
    assert_eq!(
        dentries
            .dentries
            .iter()
            .filter(|slot| slot.as_ref().is_some_and(|dentry| dentry.allocated))
            .count(),
        1
    );
}

#[test]
fn pipe_second_file_failure_releases_write_and_retries() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    for slot in &mut files.files {
        *slot = Some(fs_core::open::File::default());
    }
    files.files[31] = None;
    assert_eq!(
        create_pipe(&mut fds, &mut dentries, &mut inodes, &mut files),
        Err(-fs_core::ENOMEM)
    );
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(dentries.dentries.iter().all(|slot| slot.is_none()));
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 31);

    files.files[0] = None;
    let [r, w] = create_pipe(&mut fds, &mut dentries, &mut inodes, &mut files).unwrap();
    assert_eq!((r, w), (0, 1));
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 32);
    assert_eq!(
        inodes
            .inodes
            .iter()
            .filter(|slot| slot.as_ref().is_some_and(|inode| inode.allocated))
            .count(),
        1
    );
    assert_eq!(
        dentries
            .dentries
            .iter()
            .filter(|slot| slot.is_some())
            .count(),
        1
    );
}

#[test]
fn pipe_inode_failure_preserves_enfile() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    for slot in &mut inodes.inodes {
        *slot = Some(fs_core::inode::Inode::default());
    }
    assert_eq!(
        create_pipe(&mut fds, &mut dentries, &mut inodes, &mut files),
        Err(-fs_core::ENFILE)
    );
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(files.files.iter().all(|slot| slot.is_none()));
    assert!(dentries.dentries.iter().all(|slot| slot.is_none()));
    assert!(inodes
        .inodes
        .iter()
        .all(|slot| slot.as_ref().is_none_or(|inode| !inode.allocated)));

    inodes.inodes[0] = None;
    let [r, w] = create_pipe(&mut fds, &mut dentries, &mut inodes, &mut files).unwrap();
    assert_eq!((r, w), (0, 1));
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 2);
    assert_eq!(
        inodes
            .inodes
            .iter()
            .filter(|slot| slot.as_ref().is_some_and(|inode| inode.allocated))
            .count(),
        1
    );
    assert_eq!(
        dentries
            .dentries
            .iter()
            .filter(|slot| slot.is_some())
            .count(),
        1
    );
}
