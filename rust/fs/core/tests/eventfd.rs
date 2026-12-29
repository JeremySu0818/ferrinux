//! `do_eventfd` host cells (fs/eventfd.c:379).

use fs_core::dentry::DentryTable;
use fs_core::eventfd::*;
use fs_core::fcntl::O_CLOEXEC;
use fs_core::fdtable::FdTable;
use fs_core::inode::InodeTable;
use fs_core::open::{FileTable, O_NONBLOCK, O_RDWR};

fn setup() -> (FdTable, DentryTable, InodeTable, FileTable, EventfdTable) {
    (
        FdTable::default(),
        DentryTable::default(),
        InodeTable::default(),
        FileTable::default(),
        EventfdTable::default(),
    )
}

#[test]
fn eventfd_creation() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    let mut ctxs = EventfdTable::default();
    let fd = do_eventfd(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        42,
        EFD_SEMAPHORE | O_CLOEXEC | O_NONBLOCK,
    )
    .unwrap();
    assert_eq!(fd, 0);
    assert!(fds.get(0).unwrap().cloexec);
    let f = fds.get(0).unwrap().file;
    // Close-on-exec belongs to the descriptor alone.
    assert_eq!(files.get(f).unwrap().f_flags, O_RDWR | O_NONBLOCK);
    assert_eq!(ctxs.ctxs[0].as_ref().unwrap().count, 42);
    assert_eq!(ctxs.ctxs[0].as_ref().unwrap().id, 0);
    // Second eventfd: next id.
    let fd2 = do_eventfd(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        0,
        0,
    )
    .unwrap();
    assert_eq!(fd2, 1);
    assert_eq!(ctxs.ctxs[1].as_ref().unwrap().id, 1);
    assert!(!fds.get(1).unwrap().cloexec);
    // The file is read/write capable.
    assert_eq!(files.get(fds.get(1).unwrap().file).unwrap().f_flags, O_RDWR);
}

#[test]
fn eventfd_flag_gate() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    let mut ctxs = EventfdTable::default();
    assert_eq!(
        do_eventfd(
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            0,
            0x10
        ),
        Err(-22)
    );
    // No fd was allocated.
    assert!(fds.get(0).is_none());
}

#[test]
fn eventfd_fd_failure_releases_and_retries() {
    let (mut fds, mut dentries, mut inodes, mut files, mut ctxs) = setup();
    fds.nofile = 0;
    assert_eq!(
        do_eventfd(
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            42,
            0
        ),
        Err(-fs_core::EMFILE)
    );
    assert_eq!(ctxs.next_id, 0);
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(files.files.iter().all(|slot| slot.is_none()));
    assert!(inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(dentries.dentries.iter().all(|slot| slot.is_none()));
    assert!(ctxs.ctxs.iter().all(|slot| slot.is_none()));

    fds.nofile = fs_core::MAX_FDS as u32;
    let fd = do_eventfd(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        42,
        0,
    )
    .unwrap();
    assert_eq!(fd, 0);
    assert_eq!(ctxs.ctxs[0].as_ref().unwrap().id, 0);
    assert_eq!(ctxs.next_id, 1);
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 1);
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

#[test]
fn eventfd_inode_failure_releases_fd_and_context() {
    let (mut fds, mut dentries, mut inodes, mut files, mut ctxs) = setup();
    for slot in &mut inodes.inodes {
        *slot = Some(fs_core::inode::Inode::default());
    }
    assert_eq!(
        do_eventfd(
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            42,
            0
        ),
        Err(-fs_core::ENOMEM)
    );
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(files.files.iter().all(|slot| slot.is_none()));
    assert!(dentries.dentries.iter().all(|slot| slot.is_none()));
    assert!(ctxs.ctxs.iter().all(|slot| slot.is_none()));
    assert_eq!(ctxs.next_id, 0);
    assert!(inodes
        .inodes
        .iter()
        .all(|slot| slot.as_ref().is_none_or(|inode| !inode.allocated)));

    inodes.inodes[0] = None;
    let fd = do_eventfd(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        42,
        0,
    )
    .unwrap();
    assert_eq!(fd, 0);
    assert_eq!(ctxs.ctxs[0].as_ref().unwrap().id, 0);
    assert_eq!(ctxs.next_id, 1);
}

#[test]
fn eventfd_dentry_failure_releases_fd_inode_and_context() {
    let (mut fds, mut dentries, mut inodes, mut files, mut ctxs) = setup();
    for slot in &mut dentries.dentries {
        *slot = Some(fs_core::dentry::Dentry::default());
    }
    assert_eq!(
        do_eventfd(
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            42,
            0
        ),
        Err(-fs_core::ENOMEM)
    );
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(files.files.iter().all(|slot| slot.is_none()));
    assert!(inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(ctxs.ctxs.iter().all(|slot| slot.is_none()));
    assert_eq!(ctxs.next_id, 0);
    assert!(dentries
        .dentries
        .iter()
        .all(|slot| slot.as_ref().is_none_or(|dentry| !dentry.allocated)));

    dentries.dentries[0] = None;
    let fd = do_eventfd(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        42,
        0,
    )
    .unwrap();
    assert_eq!(fd, 0);
    assert_eq!(ctxs.ctxs[0].as_ref().unwrap().id, 0);
    assert_eq!(ctxs.next_id, 1);
}

#[test]
fn eventfd_file_failure_releases_fd_and_context() {
    let (mut fds, mut dentries, mut inodes, mut files, mut ctxs) = setup();
    for slot in &mut files.files {
        *slot = Some(fs_core::open::File::default());
    }
    assert_eq!(
        do_eventfd(
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            42,
            0
        ),
        Err(-fs_core::ENOMEM)
    );
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(dentries.dentries.iter().all(|slot| slot.is_none()));
    assert!(ctxs.ctxs.iter().all(|slot| slot.is_none()));
    assert_eq!(ctxs.next_id, 0);
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 32);

    files.files[0] = None;
    let fd = do_eventfd(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        42,
        0,
    )
    .unwrap();
    assert_eq!(fd, 0);
    assert_eq!(ctxs.ctxs[0].as_ref().unwrap().id, 0);
    assert_eq!(ctxs.next_id, 1);
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 32);
}
