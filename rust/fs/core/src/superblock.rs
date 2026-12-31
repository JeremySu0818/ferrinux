//! `struct super_block` + filesystem registration
//! (fs/super.c, include/linux/fs.h): sget, register_filesystem.

use super::{EMFILE, ENOMEM, ENOSPC, MAX_SUPERBLOCKS};

/// `MINORBITS` and `MINORMASK` from include/linux/kdev_t.h.
pub const MINORBITS: u32 = 20;
pub const MINORMASK: u64 = (1u64 << MINORBITS) - 1;

/// `MKDEV()` from include/linux/kdev_t.h.
pub const fn mkdev(major: u64, minor: u64) -> u64 {
    (major << MINORBITS) | minor
}

/// `MINOR()` from include/linux/kdev_t.h.
pub const fn minor(dev: u64) -> u32 {
    (dev & MINORMASK) as u32
}

/// `new_encode_dev()` from include/linux/kdev_t.h.  This is the encoding used
/// by the native `struct stat` copy, not the raw in-kernel `dev_t` value.
pub const fn new_encode_dev(dev: u64) -> u32 {
    let major = (dev >> MINORBITS) as u32;
    let minor = (dev & MINORMASK) as u32;
    (minor & 0xff) | (major << 8) | ((minor & !0xff) << 12)
}

/// The pinned global `unnamed_dev_ida`, backed by the existing XArray IDA
/// rather than a second fixed-capacity bitmap.  `GFP_ATOMIC` is
/// `__GFP_HIGH | __GFP_KSWAPD_RECLAIM` (0x820) in the pinned configuration.
const GFP_ATOMIC: u32 = 0x820;
static UNNAMED_DEV_IDA: rcu::slot::Slot<idr::Ida> = rcu::slot::Slot::new(idr::Ida::new());

/// `struct super_block` value model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SuperBlock {
    /// Filesystem type name (e.g. "devtmpfs").
    pub s_type: [u8; 32],
    pub s_type_len: usize,
    pub s_dev: u64,
    pub s_magic: u32,
    pub s_flags: u32,
    /// `s_iflags` (`SB_I_NODEV`, ...).
    pub s_iflags: u32,
    pub s_blocksize: u32,
    pub s_blocksize_bits: u32,
    pub s_maxbytes: u64,
    pub s_time_gran: u32,
    /// Root dentry handle.
    pub s_root: usize,
    /// `s_op` operations index.
    pub s_op: u32,
    /// `s_fs_info` tag.
    pub s_fs_info: u64,
    /// Backing-device info tag (`s_bdi`).
    pub s_bdi: u64,
    pub s_count: u32,
    /// Whether `s_dev` came from `get_anon_bdev` and must be returned to the
    /// global IDA when this superblock is destroyed.
    pub anon_dev: bool,
    pub allocated: bool,
}

impl SuperBlock {
    pub fn type_name(&self) -> &[u8] {
        &self.s_type[..self.s_type_len]
    }
}

/// `struct file_system_type` (include/linux/fs.h).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileSystemType {
    pub name: [u8; 32],
    pub name_len: usize,
    /// `fs_flags` (FS_REQUIRES_DEV, FS_USER_*, ...).
    pub fs_flags: u32,
    /// `mount` callback index.
    pub mount: u32,
    /// `kill_sb` callback index.
    pub kill_sb: u32,
}

impl FileSystemType {
    pub fn type_name(&self) -> &[u8] {
        &self.name[..self.name_len]
    }
}

/// `FS_REQUIRES_DEV` (include/linux/mount.h).
pub const FS_REQUIRES_DEV: u32 = 1 << 0;
/// `FS_USER_OWNED` (include/linux/mount.h).
pub const FS_USER_OWNED: u32 = 1 << 1;
/// `FS_USER_VISIBLE` (include/linux/mount.h).
pub const FS_USER_VISIBLE: u32 = 1 << 2;

/// Registered filesystem types + superblocks.  This type is deliberately not
/// `Clone`: duplicating anonymous superblocks would duplicate ownership of
/// their global IDA entries.
#[derive(Debug)]
pub struct FileSystemRegistry {
    pub types: [Option<FileSystemType>; 16],
    pub superblocks: [Option<SuperBlock>; MAX_SUPERBLOCKS],
}

impl Default for FileSystemRegistry {
    fn default() -> Self {
        FileSystemRegistry {
            types: core::array::from_fn(|_| None),
            superblocks: core::array::from_fn(|_| None),
        }
    }
}

impl FileSystemRegistry {
    /// `register_filesystem()` (fs/super.c): add a
    /// filesystem type; a duplicate name is `-EBUSY`.
    pub fn register_filesystem(&mut self, fs_type: FileSystemType) -> i32 {
        if self
            .types
            .iter()
            .flatten()
            .any(|t| t.type_name() == fs_type.type_name())
        {
            return -16; // -EBUSY
        }
        for slot in self.types.iter_mut() {
            if slot.is_none() {
                *slot = Some(fs_type);
                return 0;
            }
        }
        -ENOMEM
    }

    pub fn find_type(&self, name: &[u8]) -> Option<usize> {
        self.types
            .iter()
            .position(|t| t.as_ref().is_some_and(|t| t.type_name() == name))
    }

    /// `unregister_filesystem()` (fs/super.c): remove a
    /// registered type by name. Returns whether one
    /// was present.
    pub fn unregister_filesystem(&mut self, name: &[u8]) -> bool {
        if let Some(pos) = self.find_type(name) {
            self.types[pos] = None;
            true
        } else {
            false
        }
    }

    /// `get_anon_bdev()` (fs/super.c): allocate the lowest free minor in
    /// `1..=(1 << MINORBITS) - 1` and return `MKDEV(0, minor)`.
    pub fn get_anon_bdev(&self) -> Result<u64, i32> {
        let mut ida = UNNAMED_DEV_IDA.borrow();
        let id = ida.ida_alloc_range(1, MINORMASK as u32, GFP_ATOMIC);
        if id == -ENOSPC {
            return Err(-EMFILE);
        }
        if id < 0 {
            return Err(id);
        }
        Ok(mkdev(0, id as u64))
    }

    /// `free_anon_bdev()` (fs/super.c): return a minor to the global IDA.
    pub fn free_anon_bdev(&self, dev: u64) -> bool {
        let minor = minor(dev);
        let mut ida = UNNAMED_DEV_IDA.borrow();
        if !ida.ida_exists(minor) {
            return false;
        }
        ida.ida_free(minor as i32);
        true
    }

    /// `sget()` (fs/super.c): find an existing
    /// superblock for `fs_type` + `dev`, or allocate a
    /// fresh one. `get_sb` fills the root via the
    /// caller callback.
    pub fn sget(
        &mut self,
        fs_type: &[u8],
        dev: u64,
        get_sb: impl FnOnce(&mut SuperBlock),
    ) -> Result<usize, i32> {
        self.sget_inner(fs_type, dev, false, get_sb)
    }

    /// `sget_fc(..., set_anon_super_fc)`: allocate a fresh anonymous device
    /// and superblock.  If superblock storage is exhausted, return the device
    /// to the IDA rather than leaking it.
    pub fn sget_anon(
        &mut self,
        fs_type: &[u8],
        get_sb: impl FnOnce(&mut SuperBlock),
    ) -> Result<usize, i32> {
        let dev = self.get_anon_bdev()?;
        match self.sget_inner(fs_type, dev, true, get_sb) {
            Ok(handle) => Ok(handle),
            Err(error) => {
                self.free_anon_bdev(dev);
                Err(error)
            }
        }
    }

    fn sget_inner(
        &mut self,
        fs_type: &[u8],
        dev: u64,
        anon_dev: bool,
        get_sb: impl FnOnce(&mut SuperBlock),
    ) -> Result<usize, i32> {
        for (i, slot) in self.superblocks.iter().enumerate() {
            if let Some(sb) = slot {
                if sb.allocated && sb.type_name() == fs_type && sb.s_dev == dev {
                    return Ok(i);
                }
            }
        }
        for (i, slot) in self.superblocks.iter_mut().enumerate() {
            if slot.is_none() {
                let mut sb = SuperBlock {
                    s_dev: dev,
                    s_count: 1,
                    anon_dev,
                    allocated: true,
                    ..Default::default()
                };
                sb.s_type_len = fs_type.len().min(32);
                sb.s_type[..sb.s_type_len].copy_from_slice(&fs_type[..sb.s_type_len]);
                get_sb(&mut sb);
                *slot = Some(sb);
                return Ok(i);
            }
        }
        Err(-ENOMEM)
    }

    pub fn get(&self, handle: usize) -> Option<&SuperBlock> {
        self.superblocks.get(handle).and_then(|s| s.as_ref())
    }
    pub fn get_mut(&mut self, handle: usize) -> Option<&mut SuperBlock> {
        self.superblocks.get_mut(handle).and_then(|s| s.as_mut())
    }

    /// `sput()` (fs/super.c): drop a superblock
    /// reference; at zero the superblock is torn down.
    pub fn sput(&mut self, handle: usize) -> bool {
        let (count, dev, anon_dev) = {
            let Some(sb) = self.get_mut(handle) else {
                return false;
            };
            if sb.s_count == 0 {
                return false;
            }
            sb.s_count -= 1;
            (sb.s_count, sb.s_dev, sb.anon_dev)
        };
        if count == 0 {
            self.superblocks[handle] = None;
            if anon_dev {
                self.free_anon_bdev(dev);
            }
        }
        true
    }

    /// `get_superblock()` by root dentry (the
    /// `mnt->mnt_sb` accessor).
    pub fn sb_for_root(&self, root: usize) -> Option<usize> {
        self.superblocks.iter().position(|s| {
            s.as_ref()
                .is_some_and(|sb| sb.allocated && sb.s_root == root)
        })
    }
}

/// `sget_user()` (fs/super.c): sget with an idmap;
/// modeled as `sget` (idmap is a recorded seam).
pub fn sget_user(
    reg: &mut FileSystemRegistry,
    fs_type: &[u8],
    dev: u64,
    get_sb: impl FnOnce(&mut SuperBlock),
) -> Result<usize, i32> {
    reg.sget(fs_type, dev, get_sb)
}

/// `s_is_read_only()` (include/linux/fs.h).
pub fn s_is_read_only(sb: &SuperBlock) -> bool {
    sb.s_flags & super::MS_RDONLY != 0
}

/// `s_is_dev` / `s_is_removed` helpers.
pub fn sb_dev_name(sb: &SuperBlock) -> Option<u64> {
    if sb.s_dev == 0 {
        None
    } else {
        Some(sb.s_dev)
    }
}
