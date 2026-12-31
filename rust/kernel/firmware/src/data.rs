//! Mutable initramfs inode extents.
//!
//! The original decompressed archive remains at the front of the byte array.
//! Modified inode extents are allocated after it. Growing or shrinking one
//! extent moves only later modified extents, so unmodified archive offsets stay
//! valid. All capacity checks precede mutation; a failed operation leaves the
//! byte array, extent table, and file metadata unchanged.

use super::{FwFile, FwTable, EINVAL, ENOENT, ENOMEM, ENOSPC, FW_TABLE_MAX};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FwExtent {
    pub inode_id: u64,
    pub offset: usize,
    pub len: usize,
}

/// The mutable extent index. The byte storage and logical end are supplied by
/// the caller, allowing the initramfs array to remain the single data owner.
pub struct FwDataTable {
    extents: [Option<FwExtent>; FW_TABLE_MAX],
}

impl FwDataTable {
    pub const fn new() -> Self {
        Self {
            extents: [const { None }; FW_TABLE_MAX],
        }
    }

    pub fn get(&self, inode_id: u64) -> Option<FwExtent> {
        self.extents
            .iter()
            .flatten()
            .find(|extent| extent.inode_id == inode_id)
            .copied()
    }

    fn file(table: &FwTable, inode_id: u64) -> Option<FwFile> {
        table
            .files
            .iter()
            .flatten()
            .find(|file| file.inode_id == inode_id)
            .copied()
    }

    fn validate_time(time: (i64, i64)) -> Result<(), i32> {
        let (sec, nsec) = time;
        if sec < 0 || sec > u32::MAX as i64 || !(0..1_000_000_000).contains(&nsec) {
            return Err(EINVAL);
        }
        Ok(())
    }

    fn ensure_capacity(
        &self,
        io: &mut FwDataIo<'_>,
        inode_id: u64,
        new_len: usize,
    ) -> Result<(), i32> {
        if self.get(inode_id).is_some() {
            return Ok(());
        }
        let file = Self::file(io.table, inode_id).ok_or(ENOENT)?;
        let end = file.offset.checked_add(file.len).ok_or(EINVAL)?;
        if end > *io.used || end > io.bytes.len() {
            return Err(EINVAL);
        }
        let additional = file
            .len
            .checked_add(new_len.saturating_sub(file.len))
            .ok_or(ENOSPC)?;
        let required = io.used.checked_add(additional).ok_or(ENOSPC)?;
        if required > io.bytes.len() {
            return Err(ENOSPC);
        }
        if self.extents.iter().all(|entry| entry.is_some()) {
            return Err(ENOMEM);
        }
        Ok(())
    }

    fn ensure(&mut self, io: &mut FwDataIo<'_>, inode_id: u64) -> Result<FwExtent, i32> {
        if let Some(extent) = self.get(inode_id) {
            return Ok(extent);
        }
        let file = Self::file(io.table, inode_id).ok_or(ENOENT)?;
        let end = file.offset.checked_add(file.len).ok_or(EINVAL)?;
        if end > *io.used || end > io.bytes.len() {
            return Err(EINVAL);
        }
        let slot = self
            .extents
            .iter_mut()
            .position(|entry| entry.is_none())
            .ok_or(ENOMEM)?;
        let offset = *io.used;
        let new_used = offset.checked_add(file.len).ok_or(ENOSPC)?;
        if new_used > io.bytes.len() {
            return Err(ENOSPC);
        }
        io.bytes.copy_within(file.offset..end, offset);
        *io.used = new_used;
        let extent = FwExtent {
            inode_id,
            offset,
            len: file.len,
        };
        self.extents[slot] = Some(extent);
        Ok(extent)
    }

    fn make_room(
        &mut self,
        io: &mut FwDataIo<'_>,
        inode_id: u64,
        new_len: usize,
    ) -> Result<(), i32> {
        let extent = self.get(inode_id).ok_or(ENOENT)?;
        if new_len == extent.len {
            return Ok(());
        }
        let index = self
            .extents
            .iter()
            .position(|entry| {
                entry
                    .as_ref()
                    .is_some_and(|entry| entry.inode_id == inode_id)
            })
            .ok_or(ENOENT)?;
        let used = *io.used;
        let tail = extent.offset.checked_add(extent.len).ok_or(EINVAL)?;
        if tail > used || used > io.bytes.len() {
            return Err(EINVAL);
        }
        if new_len > extent.len {
            let delta = new_len - extent.len;
            let new_used = used.checked_add(delta).ok_or(ENOSPC)?;
            if new_used > io.bytes.len() {
                return Err(ENOSPC);
            }
            for later in self.extents[index + 1..].iter().flatten() {
                later.offset.checked_add(delta).ok_or(EINVAL)?;
            }
            io.bytes.copy_within(tail..used, tail + delta);
            for later in self.extents[index + 1..].iter_mut().flatten() {
                later.offset += delta;
            }
            io.bytes[tail..tail + delta].fill(0);
            *io.used = new_used;
        } else {
            let delta = extent.len - new_len;
            let remove_start = extent.offset + new_len;
            let remove_end = tail;
            for later in self.extents[index + 1..].iter().flatten() {
                later.offset.checked_sub(delta).ok_or(EINVAL)?;
            }
            io.bytes.copy_within(remove_end..used, remove_start);
            for later in self.extents[index + 1..].iter_mut().flatten() {
                later.offset -= delta;
            }
            let new_used = used - delta;
            io.bytes[new_used..used].fill(0);
            *io.used = new_used;
        }
        self.extents[index] = Some(FwExtent {
            len: new_len,
            ..extent
        });
        Ok(())
    }

    fn sync_all(&self, table: &mut FwTable) {
        for file in table.files.iter_mut().flatten() {
            if let Some(extent) = self.get(file.inode_id) {
                file.offset = extent.offset;
                file.len = extent.len;
            }
        }
    }

    fn publish(
        &self,
        io: &mut FwDataIo<'_>,
        inode_id: u64,
        time: (i64, i64),
        allocated_len: usize,
    ) {
        self.sync_all(io.table);
        let (sec, nsec) = time;
        for file in io.table.files.iter_mut().flatten() {
            if file.inode_id == inode_id {
                file.allocated_len = allocated_len;
                file.mtime = sec as u32;
                file.ctime_sec = sec;
                file.ctime_nsec = nsec;
            }
        }
    }

    fn publish_zero(&self, io: &mut FwDataIo<'_>, inode_id: u64, time: (i64, i64)) {
        let (sec, nsec) = time;
        for file in io.table.files.iter_mut().flatten() {
            if file.inode_id == inode_id {
                file.len = 0;
                file.allocated_len = 0;
                file.mtime = sec as u32;
                file.ctime_sec = sec;
                file.ctime_nsec = nsec;
            }
        }
    }

    pub fn write(
        &mut self,
        io: &mut FwDataIo<'_>,
        inode_id: u64,
        pos: usize,
        data: &[u8],
        time: (i64, i64),
    ) -> Result<(), i32> {
        if data.is_empty() {
            return Ok(());
        }
        Self::validate_time(time)?;
        let file = Self::file(io.table, inode_id).ok_or(ENOENT)?;
        let (offset, base_len) = self
            .get(inode_id)
            .map_or((*io.used, file.len), |extent| (extent.offset, extent.len));
        let relative_end = pos.checked_add(data.len()).ok_or(EINVAL)?;
        let new_len = base_len.max(relative_end);
        let allocated_len = file.allocated_len.max(relative_end);
        let start = offset.checked_add(pos).ok_or(EINVAL)?;
        let end = start.checked_add(data.len()).ok_or(EINVAL)?;
        self.ensure_capacity(io, inode_id, new_len)?;
        if end > io.bytes.len() {
            return Err(ENOSPC);
        }
        self.ensure(io, inode_id)?;
        self.make_room(io, inode_id, new_len)?;
        debug_assert_eq!(self.get(inode_id).map(|extent| extent.offset), Some(offset));
        io.bytes[start..end].copy_from_slice(data);
        self.publish(io, inode_id, time, allocated_len);
        Ok(())
    }

    pub fn truncate(
        &mut self,
        io: &mut FwDataIo<'_>,
        inode_id: u64,
        new_len: usize,
        time: (i64, i64),
    ) -> Result<(), i32> {
        Self::validate_time(time)?;
        let file = Self::file(io.table, inode_id).ok_or(ENOENT)?;
        let allocated_len = file.allocated_len.min(new_len);
        if new_len == 0 && self.get(inode_id).is_none() {
            self.publish_zero(io, inode_id, time);
            return Ok(());
        }
        self.ensure_capacity(io, inode_id, new_len)?;
        self.ensure(io, inode_id)?;
        self.make_room(io, inode_id, new_len)?;
        self.publish(io, inode_id, time, allocated_len);
        Ok(())
    }
}

impl Default for FwDataTable {
    fn default() -> Self {
        Self::new()
    }
}

/// Borrows the file metadata, mutable byte array, and logical data end for one
/// mutation. The array may be larger than `used` to permit growth.
pub struct FwDataIo<'a> {
    pub table: &'a mut FwTable,
    pub bytes: &'a mut [u8],
    pub used: &'a mut usize,
}

impl<'a> FwDataIo<'a> {
    pub fn new(table: &'a mut FwTable, bytes: &'a mut [u8], used: &'a mut usize) -> Self {
        Self { table, bytes, used }
    }
}
