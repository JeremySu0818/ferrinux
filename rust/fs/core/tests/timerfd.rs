//! `timerfd_create` host cells (fs/timerfd.c:424).

use fs_core::dentry::DentryTable;
use fs_core::fdtable::FdTable;
use fs_core::inode::InodeTable;
use fs_core::open::{FileTable, O_NONBLOCK, O_RDWR};
use fs_core::permission::Cred;
use fs_core::timerfd::*;

fn setup() -> (FdTable, DentryTable, InodeTable, FileTable, TimerfdTable) {
    (
        FdTable::default(),
        DentryTable::default(),
        InodeTable::default(),
        FileTable::default(),
        TimerfdTable::default(),
    )
}

#[test]
fn timerfd_creation_and_clock_gates() {
    let (mut fds, mut dentries, mut inodes, mut files, mut ctxs) = setup();
    let user = Cred::new(1000, 1000);
    // MONOTONIC ok; file flags carry O_NONBLOCK.
    let fd = timerfd_create(
        &user,
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        CLOCK_MONOTONIC,
        O_NONBLOCK | TFD_CLOEXEC,
    )
    .unwrap();
    assert_eq!(fd, 0);
    assert!(fds.close_on_exec(fd));
    assert_eq!(
        files.get(fds.get(0).unwrap().file).unwrap().f_flags,
        O_RDWR | O_NONBLOCK
    );
    assert_eq!(ctxs.ctxs[0].as_ref().unwrap().clockid, CLOCK_MONOTONIC);
    // Unknown clockid: -EINVAL.
    assert_eq!(
        timerfd_create(
            &user,
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            42,
            0
        ),
        Err(-22)
    );
    // Alarm clocks need CAP_WAKE_ALARM.
    assert_eq!(
        timerfd_create(
            &user,
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            CLOCK_REALTIME_ALARM,
            0
        ),
        Err(-1)
    );
    let privileged = Cred::new(1000, 1000).with_cap(CAP_WAKE_ALARM);
    assert!(timerfd_create(
        &privileged,
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        CLOCK_BOOTTIME_ALARM,
        0
    )
    .is_ok());
}

#[test]
fn timerfd_flag_gate() {
    let (mut fds, mut dentries, mut inodes, mut files, mut ctxs) = setup();
    let user = Cred::new(1000, 1000);
    // TFD_TIMER_ABSTIME is a settime flag, not a create flag.
    assert_eq!(
        timerfd_create(
            &user,
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            CLOCK_MONOTONIC,
            0x1
        ),
        Err(-22)
    );
    assert!(fds.get(0).is_none());
}

#[test]
fn timerfd_fd_failure_releases_and_retries() {
    let (mut fds, mut dentries, mut inodes, mut files, mut ctxs) = setup();
    fds.nofile = 0;
    let user = Cred::new(1000, 1000);
    assert_eq!(
        timerfd_create(
            &user,
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            CLOCK_MONOTONIC,
            0,
        ),
        Err(-fs_core::EMFILE)
    );
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(files.files.iter().all(|slot| slot.is_none()));
    assert!(inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(dentries.dentries.iter().all(|slot| slot.is_none()));
    assert!(ctxs.ctxs.iter().all(|slot| slot.is_none()));

    fds.nofile = fs_core::MAX_FDS as u32;
    let fd = timerfd_create(
        &user,
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        CLOCK_MONOTONIC,
        0,
    )
    .unwrap();
    assert_eq!(fd, 0);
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
    assert_eq!(ctxs.ctxs.iter().filter(|slot| slot.is_some()).count(), 1);
}

#[test]
fn timerfd_inode_failure_releases_fd_and_context() {
    let (mut fds, mut dentries, mut inodes, mut files, mut ctxs) = setup();
    for slot in &mut inodes.inodes {
        *slot = Some(fs_core::inode::Inode::default());
    }
    let user = Cred::new(1000, 1000);
    assert_eq!(
        timerfd_create(
            &user,
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            CLOCK_MONOTONIC,
            0,
        ),
        Err(-fs_core::ENOMEM)
    );
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(files.files.iter().all(|slot| slot.is_none()));
    assert!(dentries.dentries.iter().all(|slot| slot.is_none()));
    assert!(ctxs.ctxs.iter().all(|slot| slot.is_none()));
    assert_eq!(
        inodes
            .inodes
            .iter()
            .filter(|slot| slot.as_ref().is_some_and(|inode| inode.allocated))
            .count(),
        0
    );

    inodes.inodes[0] = None;
    let fd = timerfd_create(
        &user,
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        CLOCK_MONOTONIC,
        0,
    )
    .unwrap();
    assert_eq!(fd, 0);
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 1);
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
    assert_eq!(ctxs.ctxs.iter().filter(|slot| slot.is_some()).count(), 1);
}

#[test]
fn timerfd_dentry_failure_releases_fd_inode_and_context() {
    let (mut fds, mut dentries, mut inodes, mut files, mut ctxs) = setup();
    for slot in &mut dentries.dentries {
        *slot = Some(fs_core::dentry::Dentry::default());
    }
    let user = Cred::new(1000, 1000);
    assert_eq!(
        timerfd_create(
            &user,
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            CLOCK_MONOTONIC,
            0,
        ),
        Err(-fs_core::ENOMEM)
    );
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(files.files.iter().all(|slot| slot.is_none()));
    assert!(inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(ctxs.ctxs.iter().all(|slot| slot.is_none()));
    assert_eq!(
        dentries
            .dentries
            .iter()
            .filter(|slot| slot.as_ref().is_some_and(|dentry| dentry.allocated))
            .count(),
        0
    );

    dentries.dentries[0] = None;
    let fd = timerfd_create(
        &user,
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        CLOCK_MONOTONIC,
        0,
    )
    .unwrap();
    assert_eq!(fd, 0);
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 1);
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
    assert_eq!(ctxs.ctxs.iter().filter(|slot| slot.is_some()).count(), 1);
}

#[test]
fn timerfd_file_failure_releases_fd_and_context() {
    let (mut fds, mut dentries, mut inodes, mut files, mut ctxs) = setup();
    for slot in &mut files.files {
        *slot = Some(fs_core::open::File::default());
    }
    let user = Cred::new(1000, 1000);
    assert_eq!(
        timerfd_create(
            &user,
            &mut fds,
            &mut dentries,
            &mut inodes,
            &mut files,
            &mut ctxs,
            CLOCK_MONOTONIC,
            0,
        ),
        Err(-fs_core::ENOMEM)
    );
    assert!(fds.fds.iter().all(|slot| slot.is_none()));
    assert!(inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(dentries.dentries.iter().all(|slot| slot.is_none()));
    assert!(ctxs.ctxs.iter().all(|slot| slot.is_none()));
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 32);

    files.files[0] = None;
    let fd = timerfd_create(
        &user,
        &mut fds,
        &mut dentries,
        &mut inodes,
        &mut files,
        &mut ctxs,
        CLOCK_MONOTONIC,
        0,
    )
    .unwrap();
    assert_eq!(fd, 0);
    assert_eq!(files.files.iter().filter(|slot| slot.is_some()).count(), 32);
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
    assert_eq!(ctxs.ctxs.iter().filter(|slot| slot.is_some()).count(), 1);
}
