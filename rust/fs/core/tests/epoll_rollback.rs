//! Failure atomicity for `do_epoll_create` (`fs/eventpoll.c:2509`).

use fs_core::dentry::{Dentry, DentryTable};
use fs_core::epoll::{do_epoll_create, EpollTable};
use fs_core::fdtable::FdTable;
use fs_core::inode::{Inode, InodeTable};
use fs_core::open::{File, FileTable};
use fs_core::{EMFILE, ENOMEM};

fn counts(
    eps: &EpollTable,
    inodes: &InodeTable,
    dentries: &DentryTable,
    files: &FileTable,
    fds: &FdTable,
) -> [usize; 5] {
    [
        eps.eps.iter().flatten().count(),
        inodes.inodes.iter().flatten().count(),
        dentries.dentries.iter().flatten().count(),
        files.files.iter().flatten().count(),
        fds.fds.iter().flatten().count(),
    ]
}

#[test]
fn fd_exhaustion_leaves_no_creation_allocations_and_retries() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    let mut eps = EpollTable::default();
    fds.nofile = 0;

    let before = counts(&eps, &inodes, &dentries, &files, &fds);
    assert_eq!(
        do_epoll_create(
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut eps,
            0
        ),
        Err(-EMFILE)
    );
    assert_eq!(counts(&eps, &inodes, &dentries, &files, &fds), before);

    fds.nofile = fds.fds.len() as u32;
    assert!(do_epoll_create(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut eps,
        0
    )
    .is_ok());
    assert_eq!(
        counts(&eps, &inodes, &dentries, &files, &fds),
        [1, 1, 1, 1, 1]
    );
}

#[test]
fn inode_exhaustion_releases_reserved_fd_and_epoll() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    let mut eps = EpollTable::default();
    inodes.inodes.fill(Some(Inode::default()));

    let before = counts(&eps, &inodes, &dentries, &files, &fds);
    assert_eq!(
        do_epoll_create(
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut eps,
            0
        ),
        Err(-ENOMEM)
    );
    assert_eq!(counts(&eps, &inodes, &dentries, &files, &fds), before);

    inodes.inodes.fill(None);
    assert!(do_epoll_create(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut eps,
        0
    )
    .is_ok());
    assert_eq!(
        counts(&eps, &inodes, &dentries, &files, &fds),
        [1, 1, 1, 1, 1]
    );
}

#[test]
fn dentry_exhaustion_releases_reserved_fd_and_inode() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    let mut eps = EpollTable::default();
    dentries.dentries.fill(Some(Dentry::default()));

    let before = counts(&eps, &inodes, &dentries, &files, &fds);
    assert_eq!(
        do_epoll_create(
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut eps,
            0
        ),
        Err(-ENOMEM)
    );
    assert_eq!(counts(&eps, &inodes, &dentries, &files, &fds), before);

    dentries.dentries.fill(None);
    assert!(do_epoll_create(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut eps,
        0
    )
    .is_ok());
    assert_eq!(
        counts(&eps, &inodes, &dentries, &files, &fds),
        [1, 1, 1, 1, 1]
    );
}

#[test]
fn file_exhaustion_releases_reserved_fd_inode_and_dentry() {
    let mut fds = FdTable::default();
    let mut dentries = DentryTable::default();
    let mut inodes = InodeTable::default();
    let mut files = FileTable::default();
    let mut eps = EpollTable::default();
    files.files.fill(Some(File::default()));

    let before = counts(&eps, &inodes, &dentries, &files, &fds);
    assert_eq!(
        do_epoll_create(
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut eps,
            0
        ),
        Err(-ENOMEM)
    );
    assert_eq!(counts(&eps, &inodes, &dentries, &files, &fds), before);

    files.files.fill(None);
    assert!(do_epoll_create(
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut eps,
        0
    )
    .is_ok());
    assert_eq!(
        counts(&eps, &inodes, &dentries, &files, &fds),
        [1, 1, 1, 1, 1]
    );
}
