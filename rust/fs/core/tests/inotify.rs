//! `do_inotify_init` / `inotify_add_watch` /
//! `inotify_rm_watch` host cells
//! (fs/notify/inotify/inotify_user.c).

use fs_core::dentry::DentryTable;
use fs_core::fdtable::FdTable;
use fs_core::inode::InodeTable;
use fs_core::inotify::*;
use fs_core::open::FileTable;
use fs_core::*;

struct World {
    fds: FdTable,
    files: FileTable,
    dentries: DentryTable,
    inodes: InodeTable,
    groups: InotifyTable,
    file: usize,
    dir: usize,
}

fn empty_world() -> World {
    World {
        fds: FdTable::default(),
        files: FileTable::default(),
        dentries: DentryTable::default(),
        inodes: InodeTable::default(),
        groups: InotifyTable::default(),
        file: usize::MAX,
        dir: usize::MAX,
    }
}

fn world() -> World {
    let mut world = empty_world();
    let file = world.inodes.new_inode(0).unwrap();
    world.file = file;
    world.inodes.get_mut(file).unwrap().i_mode = S_IFREG | 0o644;
    let dir = world.inodes.new_inode(0).unwrap();
    world.dir = dir;
    world.inodes.get_mut(dir).unwrap().i_mode = S_IFDIR | 0o755;
    world
}

fn create_empty(world: &mut World) -> Result<usize, i32> {
    do_inotify_init(
        &mut world.fds,
        &mut world.dentries,
        &mut world.inodes,
        &mut world.files,
        &mut world.groups,
        0,
    )
}

#[test]
fn inotify_init_and_watch_create() {
    let mut w = world();
    let fd = do_inotify_init(
        &mut w.fds,
        &mut w.dentries,
        &mut w.inodes,
        &mut w.files,
        &mut w.groups,
        IN_CLOEXEC | IN_NONBLOCK,
    )
    .unwrap();
    assert_eq!(fd, 0);
    assert!(w.fds.get(0).unwrap().cloexec);
    assert_eq!(
        w.files.get(w.fds.get(fd).unwrap().file).unwrap().f_flags,
        IN_NONBLOCK
    );
    // Watch the regular file: wd 1, mask gets FS_UNMOUNT.
    let wd = inotify_add_watch(
        &w.fds,
        &w.files,
        &w.dentries,
        &w.inodes,
        &mut w.groups,
        fd as i32,
        &mut |flags| {
            assert_eq!(flags, LOOKUP_FOLLOW);
            Ok(w.file)
        },
        IN_MODIFY | IN_ACCESS,
    )
    .unwrap();
    assert_eq!(wd, 1);
    let watch = w.groups.groups[0]
        .as_ref()
        .unwrap()
        .watches
        .iter()
        .find(|x| x.is_some())
        .unwrap()
        .as_ref()
        .unwrap();
    assert_eq!(watch.mask, FS_UNMOUNT | IN_MODIFY | IN_ACCESS);
    // Watch the directory: child events join the mask.
    let wd = inotify_add_watch(
        &w.fds,
        &w.files,
        &w.dentries,
        &w.inodes,
        &mut w.groups,
        fd as i32,
        &mut |flags| {
            assert_eq!(flags, LOOKUP_FOLLOW);
            Ok(w.dir)
        },
        IN_CREATE,
    )
    .unwrap();
    assert_eq!(wd, 2);
    let watch = w.groups.groups[0]
        .as_ref()
        .unwrap()
        .watches
        .iter()
        .find(|x| x.as_ref().is_some_and(|x| x.wd == 2))
        .unwrap()
        .as_ref()
        .unwrap();
    assert_eq!(watch.mask, FS_UNMOUNT | FS_EVENT_ON_CHILD | IN_CREATE);
}

#[test]
fn inotify_watch_update_rules() {
    let mut w = world();
    let fd = do_inotify_init(
        &mut w.fds,
        &mut w.dentries,
        &mut w.inodes,
        &mut w.files,
        &mut w.groups,
        0,
    )
    .unwrap();
    assert_eq!(
        inotify_add_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            &mut |_| Ok(w.file),
            IN_MODIFY
        ),
        Ok(1)
    );
    // IN_MASK_CREATE on an existing watch: -EEXIST.
    assert_eq!(
        inotify_add_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            &mut |_| Ok(w.file),
            IN_MODIFY | IN_MASK_CREATE
        ),
        Err(-17)
    );
    // IN_MASK_ADD merges; without it the mask is replaced.
    assert_eq!(
        inotify_add_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            &mut |_| Ok(w.file),
            IN_ACCESS | IN_MASK_ADD
        ),
        Ok(1)
    );
    let watch = w.groups.groups[0]
        .as_ref()
        .unwrap()
        .watches
        .iter()
        .find(|x| x.is_some())
        .unwrap()
        .as_ref()
        .unwrap();
    assert_eq!(watch.mask, FS_UNMOUNT | IN_MODIFY | IN_ACCESS);
    assert_eq!(
        inotify_add_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            &mut |_| Ok(w.file),
            IN_OPEN
        ),
        Ok(1)
    );
    let watch = w.groups.groups[0]
        .as_ref()
        .unwrap()
        .watches
        .iter()
        .find(|x| x.is_some())
        .unwrap()
        .as_ref()
        .unwrap();
    assert_eq!(watch.mask, FS_UNMOUNT | IN_OPEN);
    // IN_MASK_ADD + IN_MASK_CREATE: -EINVAL.
    assert_eq!(
        inotify_add_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            &mut |_| Ok(w.file),
            IN_MODIFY | IN_MASK_ADD | IN_MASK_CREATE
        ),
        Err(-22)
    );
    // rm_watch removes; a second removal is -EINVAL.
    assert_eq!(
        inotify_rm_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            1
        ),
        0
    );
    assert_eq!(
        inotify_rm_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            1
        ),
        -22
    );
}

#[test]
fn inotify_gates() {
    let mut w = world();
    // Bad init flag: -EINVAL.
    assert_eq!(
        do_inotify_init(
            &mut w.fds,
            &mut w.dentries,
            &mut w.inodes,
            &mut w.files,
            &mut w.groups,
            0x10
        ),
        Err(-22)
    );
    let fd = do_inotify_init(
        &mut w.fds,
        &mut w.dentries,
        &mut w.inodes,
        &mut w.files,
        &mut w.groups,
        0,
    )
    .unwrap();
    // Unknown mask bit: -EINVAL; empty mask: -EINVAL.
    assert_eq!(
        inotify_add_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            &mut |_| Ok(w.file),
            0x100000
        ),
        Err(-22)
    );
    assert_eq!(
        inotify_add_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            &mut |_| Ok(w.file),
            0
        ),
        Err(-22)
    );
    // Unknown fd: -EBADF.
    assert_eq!(
        inotify_add_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            42,
            &mut |_| Ok(w.file),
            IN_MODIFY
        ),
        Err(-9)
    );
    // IN_DONT_FOLLOW / IN_ONLYDIR lookup flags.
    assert_eq!(
        inotify_add_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            &mut |flags| {
                assert_eq!(flags, 0);
                Ok(w.file)
            },
            IN_MODIFY | IN_DONT_FOLLOW
        ),
        Ok(1)
    );
    assert_eq!(
        inotify_add_watch(
            &w.fds,
            &w.files,
            &w.dentries,
            &w.inodes,
            &mut w.groups,
            fd as i32,
            &mut |flags| {
                assert_eq!(flags, LOOKUP_FOLLOW | LOOKUP_DIRECTORY);
                Ok(w.dir)
            },
            IN_CREATE | IN_ONLYDIR
        ),
        Ok(2)
    );
}

#[test]
fn inotify_fd_failure_releases_and_retries() {
    let mut w = empty_world();
    w.fds.nofile = 0;
    assert_eq!(create_empty(&mut w), Err(-fs_core::EMFILE));
    assert!(w.fds.fds.iter().all(|slot| slot.is_none()));
    assert!(w.files.files.iter().all(|slot| slot.is_none()));
    assert!(w.inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(w.dentries.dentries.iter().all(|slot| slot.is_none()));
    assert!(w.groups.groups.iter().all(|slot| slot.is_none()));

    w.fds.nofile = fs_core::MAX_FDS as u32;
    let fd = create_empty(&mut w).unwrap();
    assert_eq!(fd, 0);
    assert!(w.groups.groups[0].as_ref().unwrap().allocated);
    assert_eq!(w.groups.groups[0].as_ref().unwrap().next_wd, 1);
    assert_eq!(
        w.files.files.iter().filter(|slot| slot.is_some()).count(),
        1
    );
    assert_eq!(
        w.inodes.inodes.iter().filter(|slot| slot.is_some()).count(),
        1
    );
    assert_eq!(
        w.dentries
            .dentries
            .iter()
            .filter(|slot| slot.is_some())
            .count(),
        1
    );
}

#[test]
fn inotify_inode_failure_releases_fd_and_group() {
    let mut w = empty_world();
    for slot in &mut w.inodes.inodes {
        *slot = Some(fs_core::inode::Inode::default());
    }
    assert_eq!(create_empty(&mut w), Err(-fs_core::ENOMEM));
    assert!(w.fds.fds.iter().all(|slot| slot.is_none()));
    assert!(w.files.files.iter().all(|slot| slot.is_none()));
    assert!(w.dentries.dentries.iter().all(|slot| slot.is_none()));
    assert!(w.groups.groups.iter().all(|slot| slot.is_none()));
    assert!(w
        .inodes
        .inodes
        .iter()
        .all(|slot| slot.as_ref().is_none_or(|inode| !inode.allocated)));

    w.inodes.inodes[0] = None;
    let fd = create_empty(&mut w).unwrap();
    assert_eq!(fd, 0);
    assert!(w.groups.groups[0].as_ref().unwrap().allocated);
}

#[test]
fn inotify_dentry_failure_releases_fd_inode_and_group() {
    let mut w = empty_world();
    for slot in &mut w.dentries.dentries {
        *slot = Some(fs_core::dentry::Dentry::default());
    }
    assert_eq!(create_empty(&mut w), Err(-fs_core::ENOMEM));
    assert!(w.fds.fds.iter().all(|slot| slot.is_none()));
    assert!(w.files.files.iter().all(|slot| slot.is_none()));
    assert!(w.inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(w.groups.groups.iter().all(|slot| slot.is_none()));
    assert!(w
        .dentries
        .dentries
        .iter()
        .all(|slot| slot.as_ref().is_none_or(|dentry| !dentry.allocated)));

    w.dentries.dentries[0] = None;
    let fd = create_empty(&mut w).unwrap();
    assert_eq!(fd, 0);
    assert!(w.groups.groups[0].as_ref().unwrap().allocated);
}

#[test]
fn inotify_file_failure_releases_fd_inode_dentry_and_group() {
    let mut w = empty_world();
    for slot in &mut w.files.files {
        *slot = Some(fs_core::open::File::default());
    }
    assert_eq!(create_empty(&mut w), Err(-fs_core::ENOMEM));
    assert!(w.fds.fds.iter().all(|slot| slot.is_none()));
    assert!(w.inodes.inodes.iter().all(|slot| slot.is_none()));
    assert!(w.dentries.dentries.iter().all(|slot| slot.is_none()));
    assert!(w.groups.groups.iter().all(|slot| slot.is_none()));
    assert_eq!(
        w.files.files.iter().filter(|slot| slot.is_some()).count(),
        w.files.files.len()
    );

    w.files.files[0] = None;
    let fd = create_empty(&mut w).unwrap();
    assert_eq!(fd, 0);
    assert!(w.groups.groups[0].as_ref().unwrap().allocated);
    assert_eq!(
        w.files.files.iter().filter(|slot| slot.is_some()).count(),
        w.files.files.len()
    );
}
