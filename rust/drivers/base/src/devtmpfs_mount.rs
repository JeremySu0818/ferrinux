//! `devtmpfs_init` / `devtmpfs_mount` (drivers/base/devtmpfs.c:411-540)
//! on the fs-core tables: `vfs_kern_mount` of the internal
//! type, `register_filesystem`, the kthread setup, and
//! `init_mount` of "dev" with `DEVTMPFS_MFLAGS`.
//!
//! `DEVTMPFS_MFLAGS` is `MS_SILENT | MS_NOEXEC | MS_NOSUID`
//! when `CONFIG_DEVTMPFS_MOUNT` (the pinned config).

use fs_core::dentry::DentryTable;
use fs_core::inode::InodeTable;
use fs_core::mount::{MountTable, Path};
use fs_core::superblock::{FileSystemRegistry, FileSystemType};
use fs_core::{ENOMEM, MS_NOEXEC, MS_NOSUID, MS_SILENT, S_IFDIR, NIL};

pub const DEVTMPFS_MFLAGS: u32 = MS_SILENT | MS_NOEXEC | MS_NOSUID;
/// The default mount options string used by `devtmpfs_init`.
pub const DEVTMPFS_MOUNT_OPTS: &[u8] = b"mode=0755";

/// Filesystem-specific root inode mode and superblock magic for an anonymous
/// nodev mount.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NodevRoot {
    pub mode: u32,
    pub magic: u32,
}

/// Build the root inode, dentry, and mount for an already selected
/// superblock.  Anonymous mounts have a unique new superblock and therefore
/// can be unwound completely if a later allocation fails.
fn build_mount(
    reg: &mut FileSystemRegistry,
    inodes: &mut InodeTable,
    dentries: &mut DentryTable,
    mounts: &mut MountTable,
    sb: usize,
    root: NodevRoot,
    flags: u32,
) -> Result<(usize, usize, usize), i32> {
    let anonymous = reg.get(sb).is_some_and(|sb| sb.anon_dev);
    let root_inode = match inodes.new_inode(sb) {
        Ok(handle) => handle,
        Err(error) => {
            if anonymous {
                reg.sput(sb);
            }
            return Err(error);
        }
    };
    if let Some(inode) = inodes.get_mut(root_inode) {
        inode.i_mode = S_IFDIR | root.mode;
        inode.i_nlink = 2;
    }
    let root = match dentries.d_alloc(NIL, b"/") {
        Ok(handle) => handle,
        Err(error) => {
            if anonymous {
                inodes.iput(root_inode);
                reg.sput(sb);
            }
            return Err(error);
        }
    };
    dentries.get_mut(root).unwrap().sb = sb;
    dentries.d_instantiate(root, root_inode);
    reg.get_mut(sb).unwrap().s_root = root;
    let mnt = match mounts.mount_nodev(sb, root, flags) {
        Ok(handle) => handle,
        Err(error) => {
            if anonymous {
                // This dentry was just allocated and has not been published in
                // a mount.  Evict it before dropping the inode and superblock.
                dentries.dentries[root] = None;
                inodes.iput(root_inode);
                reg.sput(sb);
            }
            return Err(error);
        }
    };
    Ok((sb, root, mnt))
}

/// `vfs_kern_mount()` (fs/super.c) over the model: `sget`
/// the superblock for `type`/`dev`, create the root
/// directory inode + dentry, and build a mount.
pub fn vfs_kern_mount(
    reg: &mut FileSystemRegistry,
    inodes: &mut InodeTable,
    dentries: &mut DentryTable,
    mounts: &mut MountTable,
    fs_type: &[u8],
    dev: u64,
    flags: u32,
) -> Result<(usize, usize, usize), i32> {
    let sb = reg.sget(fs_type, dev, |sb| {
        sb.s_magic = 0x64617666; // "devf"
        sb.s_blocksize = 4096;
        sb.s_blocksize_bits = 12;
    })?;
    build_mount(
        reg,
        inodes,
        dentries,
        mounts,
        sb,
        NodevRoot {
            mode: 0o755,
            magic: 0x64617666,
        },
        flags,
    )
}

/// Anonymous nodev mount with filesystem-specific root mode and magic.  The
/// superblock receives its device from `get_anon_bdev`, just as
/// `get_tree_nodev` reaches `set_anon_super_fc` in the pinned kernel.
pub fn vfs_kern_mount_anon_with(
    reg: &mut FileSystemRegistry,
    inodes: &mut InodeTable,
    dentries: &mut DentryTable,
    mounts: &mut MountTable,
    fs_type: &[u8],
    flags: u32,
    root: NodevRoot,
) -> Result<(usize, usize, usize), i32> {
    // Do not consume an IDA entry if any object table cannot provide the root
    // and mount.  The mutable tables are serialized by the fs-core model.
    if reg.superblocks.iter().all(|slot| slot.is_some())
        || inodes.inodes.iter().all(|slot| slot.is_some())
        || dentries.dentries.iter().all(|slot| slot.is_some())
        || mounts.mounts.iter().all(|slot| slot.is_some())
    {
        return Err(-ENOMEM);
    }
    let sb = reg.sget_anon(fs_type, |sb| {
        sb.s_magic = root.magic;
        sb.s_blocksize = 4096;
        sb.s_blocksize_bits = 12;
    })?;
    build_mount(reg, inodes, dentries, mounts, sb, root, flags)
}

/// Anonymous nodev mount with the devtmpfs root defaults.  Filesystem-specific
/// callers use `vfs_kern_mount_anon_with` for their own root mode and magic.
pub fn vfs_kern_mount_anon(
    reg: &mut FileSystemRegistry,
    inodes: &mut InodeTable,
    dentries: &mut DentryTable,
    mounts: &mut MountTable,
    fs_type: &[u8],
    flags: u32,
) -> Result<(usize, usize, usize), i32> {
    vfs_kern_mount_anon_with(
        reg,
        inodes,
        dentries,
        mounts,
        fs_type,
        flags,
        NodevRoot {
            mode: 0o755,
            magic: 0x64617666,
        },
    )
}

/// The `devtmpfs_init()` failure stage (devtmpfs.c:500):
/// each upstream leg has its own `pr_err` text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DevtmpfsInitOutcome {
    /// All legs succeeded: `pr_info("initialized")`.
    Initialized,
    /// `vfs_kern_mount` failed.
    MountFailed(i32),
    /// `register_filesystem` failed.
    RegisterFailed(i32),
    /// `kthread_run` failed (type unregistered).
    ThreadFailed(i32),
}

/// `devtmpfs_init()` (devtmpfs.c:500): kern-mount the
/// internal type, register the filesystem type, start
/// the kthread; on a thread failure unregister the
/// type and clear the thread.
pub fn devtmpfs_init(
    reg: &mut FileSystemRegistry,
    inodes: &mut InodeTable,
    dentries: &mut DentryTable,
    mounts: &mut MountTable,
    thread_ok: bool,
) -> DevtmpfsInitOutcome {
    if vfs_kern_mount(reg, inodes, dentries, mounts, b"devtmpfs", 0, DEVTMPFS_MFLAGS).is_err() {
        return DevtmpfsInitOutcome::MountFailed(-ENOMEM);
    }
    let mut fs_type = FileSystemType {
        name_len: 8,
        fs_flags: 0,
        ..Default::default()
    };
    fs_type.name[..8].copy_from_slice(b"devtmpfs");
    let r = reg.register_filesystem(fs_type);
    if r != 0 {
        return DevtmpfsInitOutcome::RegisterFailed(r);
    }
    if !thread_ok {
        reg.unregister_filesystem(b"devtmpfs");
        return DevtmpfsInitOutcome::ThreadFailed(-ENOMEM);
    }
    DevtmpfsInitOutcome::Initialized
}

/// `devtmpfs_mount()` (devtmpfs.c:411): auto-mount
/// "dev" when configured and the thread is running.
/// Returns the `init_mount` result (0 = mounted or
/// disabled).
pub fn devtmpfs_mount(
    mount_dev: bool,
    thread_running: bool,
    reg: &mut FileSystemRegistry,
    inodes: &mut InodeTable,
    dentries: &mut DentryTable,
    mounts: &mut MountTable,
    mountpoint: usize,
) -> Result<Path, i32> {
    if !mount_dev || !thread_running {
        return Ok(Path {
            mnt: NIL,
            dentry: NIL,
        });
    }
    let (_sb, _root, mnt) =
        vfs_kern_mount(reg, inodes, dentries, mounts, b"devtmpfs", 0, DEVTMPFS_MFLAGS)?;
    let bound = mounts.mount_bind(mnt, NIL, mountpoint)?;
    Ok(Path {
        mnt: bound,
        dentry: mountpoint,
    })
}
