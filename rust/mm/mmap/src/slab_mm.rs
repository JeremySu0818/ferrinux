// SPDX-License-Identifier: GPL-2.0-only
//! A VMA store backed by SLUB backing memory.
//!
//! `MmStruct` keeps `VmArea` values in a 64-slot inline array. This
//! store keeps only the sorted slot -> object-address map inline;
//! the `VmArea` record itself lives in a [`BackedObjectPool`] slab
//! (48-byte record in a 64-byte object). Insertion maintains
//! `vm_start` order (the `mm->mmap` list order), overlap is
//! rejected, exhaustion is `-ENOMEM`, and `unmap` returns the
//! object to the freelist for reuse. The `do_mmap` validation legs
//! still operate on `MmStruct`; this is the backed-store form of
//! the VMA array.
//!
//! Record layout (48 bytes, little-endian):
//!   0..8   vm_start: u64
//!   8..16  vm_end: u64
//!   16..24 vm_flags: u64
//!   24..32 vm_pgoff: u64
//!   32..40 vm_file: u64
//!   40     allocated: bool
//!   41     unfaulted_anon: bool

use buddy::BuddyObjModel;
use slub::cache::KmemCache;
use slub::pool::{BackedObjectPool, PoolParts};
use slub::slab::SlabError;
use slub::slabmem;

use super::{
    vma_flags_mergeable, vma_merged_flags, DetachedVma, VmArea, VmaStore, MAX_VMAS,
    VMA_STORAGE_CAP, VM_SPECIAL,
};

/// The record size in backing bytes (one pool object).
pub const VMA_RECORD_LEN: usize = 64;

/// A sorted VMA store whose records live in SLUB backing memory —
/// the page window bytes of the pool's slab (M-B.22; B4a: the
/// `'w`/`'a` lifetimes are the store's borrow of the buddy model —
/// the record model makes memmap and window one object, so the store
/// holds the model for its lifetime and passes it to the pool per
/// operation, see [`BackedObjectPool`]).
pub struct SlabMmStruct<'w, 'a: 'w> {
    /// The model borrow (the sole route to the slab records + bytes).
    model: &'w mut BuddyObjModel<'a>,
    pool: BackedObjectPool,
    /// Sorted by `vm_start`; `None` entries only trail the live prefix.
    slots: [Option<u64>; VMA_STORAGE_CAP],
    pub task_size: u64,
    pub locked_vm: u64,
    pub mmap_base: u64,
    pub brk: u64,
    pub start_brk: u64,
}

/// The store's owned parts after [`SlabMmStruct::into_parts`] (the
/// model borrow moves in — [`Self::free_mm`] returns it through the
/// pool's buddy return).
pub struct SlabMmStructParts<'w, 'a: 'w> {
    model: &'w mut BuddyObjModel<'a>,
    pool: PoolParts,
    pub slots: [Option<u64>; VMA_STORAGE_CAP],
    pub task_size: u64,
    pub locked_vm: u64,
    pub mmap_base: u64,
    pub brk: u64,
    pub start_brk: u64,
}

impl<'w, 'a: 'w> SlabMmStruct<'w, 'a> {
    /// Claim the backing slab for a 64-byte-stride cache.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        model: &'w mut BuddyObjModel<'a>,
        zonelist: &[usize],
        cache_id: u32,
        cache: &KmemCache,
        gfp: u32,
        gfp_allowed_mask: u32,
        alloc_flags: u32,
        node: i32,
    ) -> Result<Self, SlabError> {
        let record_len = VMA_RECORD_LEN as u32;
        if cache.object_size < record_len || cache.size < record_len {
            return Err(SlabError::RecordGeometryTooSmall(
                cache.object_size,
                cache.size,
                record_len,
            ));
        }
        Ok(Self {
            pool: BackedObjectPool::new(
                &mut *model,
                zonelist,
                cache_id,
                cache,
                gfp,
                gfp_allowed_mask,
                alloc_flags,
                node,
            )?,
            model,
            slots: core::array::from_fn(|_| None),
            // The MmStruct::default values.
            task_size: 0x0000_8000_0000_0000,
            locked_vm: 0,
            mmap_base: 0x0000_7fff_ffff_0000,
            brk: 0,
            start_brk: 0,
        })
    }

    /// Split into the owned [`SlabMmStructParts`] (the model borrow
    /// moves into the parts — the pool rule: the buddy return runs
    /// through [`SlabMmStructParts::free_mm`]).
    pub fn into_parts(self) -> SlabMmStructParts<'w, 'a> {
        SlabMmStructParts {
            model: self.model,
            pool: self.pool.into_parts(),
            slots: self.slots,
            task_size: self.task_size,
            locked_vm: self.locked_vm,
            mmap_base: self.mmap_base,
            brk: self.brk,
            start_brk: self.start_brk,
        }
    }

    /// `mm->map_count`.
    pub fn map_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    /// The record at `slot`, deserialised from backing.
    pub fn get(&self, slot: usize) -> Option<VmArea> {
        let addr = match self.slots.get(slot) {
            Some(Some(a)) => *a,
            _ => return None,
        };
        self.read_record(addr).ok()
    }

    /// Mutate the record at `slot` in place (read-modify-write).
    pub fn update(&mut self, slot: usize, mut f: impl FnMut(&mut VmArea)) -> bool {
        let Some(addr) = self.slots.get(slot).and_then(|s| *s) else {
            return false;
        };
        let Ok(mut vma) = self.read_record(addr) else {
            return false;
        };
        f(&mut vma);
        self.write_record(addr, &vma).is_ok()
    }

    /// Insert `vma` in `vm_start` order. `-EINVAL` for an empty
    /// range, `-EEXIST` for overlap with a live VMA, `-ENOMEM`
    /// when the slot map or the pool is exhausted. On failure no
    /// state changes.
    pub fn insert(&mut self, vma: VmArea) -> Result<usize, i32> {
        if vma.vm_start >= vma.vm_end {
            return Err(-22); // -EINVAL
        }
        let mut pos = self.map_count();
        for (i, slot) in self.slots.iter().enumerate() {
            let Some(addr) = slot else { continue };
            let Ok(other) = self.read_record(*addr) else {
                return Err(-12); // -ENOMEM (unreachable: live slot)
            };
            if vma.vm_start < other.vm_end && other.vm_start < vma.vm_end {
                return Err(-17); // -EEXIST (overlap)
            }
            if other.vm_start > vma.vm_start {
                pos = i;
                break;
            }
        }
        if self.map_count() >= MAX_VMAS || pos >= MAX_VMAS {
            return Err(-12); // -ENOMEM
        }
        let addr = self.alloc_record(&vma)?;
        self.insert_allocated(pos, addr);
        Ok(pos)
    }

    fn alloc_record(&mut self, vma: &VmArea) -> Result<u64, i32> {
        self.pool
            .alloc_write(&mut *self.model, &serialize(vma))
            .map_err(|_| -12)
    }

    fn insert_allocated(&mut self, pos: usize, addr: u64) {
        // Shift the sorted tail right and place the address. All fallible
        // record preparation has completed before this commit point.
        for j in (pos + 1..=self.map_count()).rev() {
            self.slots[j] = self.slots[j - 1];
        }
        self.slots[pos] = Some(addr);
    }

    /// `find_vma()`: the first VMA with `vm_end > addr`.
    pub fn find_vma(&self, addr: u64) -> Option<VmArea> {
        for slot in self.slots.iter().flatten() {
            if let Ok(vma) = self.read_record(*slot) {
                if vma.vm_end > addr {
                    return Some(vma);
                }
            }
        }
        None
    }

    /// `find_vma_intersection()`: the slot of the first VMA
    /// overlapping `[start, end)`.
    pub fn find_vma_intersection(&self, start: u64, end: u64) -> Option<usize> {
        self.slots.iter().enumerate().find_map(|(i, slot)| {
            let addr = (*slot)?;
            let vma = self.read_record(addr).ok()?;
            (vma.vm_start < end && start < vma.vm_end).then_some(i)
        })
    }

    /// Remove the VMA at `slot` and return its object to the
    /// freelist (recyclable by the next `insert`).
    pub fn unmap(&mut self, slot: usize) -> bool {
        let Some(addr) = self.slots.get(slot).and_then(|s| *s) else {
            return false;
        };
        if self.pool.free(&mut *self.model, addr).is_err() {
            return false;
        }
        for j in slot..self.map_count() - 1 {
            self.slots[j] = self.slots[j + 1];
        }
        self.slots[self.map_count() - 1] = None;
        true
    }

    /// Restore the left record after a failed merge removal. The failed free
    /// leaves the right object attached, so the original left record must be
    /// rewritten to avoid overlapping VMAs.
    fn rollback_record(&mut self, idx: usize, vma: VmArea) -> Result<(), i32> {
        if self.set(idx, vma) {
            Ok(())
        } else {
            Err(-12)
        }
    }

    /// Replace the record at slot `idx` (the `VmaStore` write).
    pub fn set(&mut self, idx: usize, vma: VmArea) -> bool {
        match self.slots.get(idx).copied().flatten() {
            Some(addr) => self.write_record(addr, &vma).is_ok(),
            None => false,
        }
    }

    /// Remove the slot at `idx`, freeing its backing object.
    pub fn remove_at(&mut self, idx: usize) -> bool {
        self.unmap(idx)
    }

    fn split_vma_with_cap(&mut self, idx: usize, addr: u64, cap: usize) -> Result<usize, i32> {
        if idx >= self.map_count() {
            return Err(-22);
        }
        let object_addr = self.slots[idx].ok_or(-12)?;
        let v = self.read_record(object_addr).map_err(|_| -12)?;
        if addr <= v.vm_start || addr >= v.vm_end {
            return Err(-22);
        }
        if self.map_count() >= cap {
            return Err(-12);
        }
        let mut right = v;
        right.vm_start = addr;
        right.vm_pgoff += (addr - v.vm_start) >> 12;
        // Match __split_vma: prepare the new record before changing the
        // original. The slot commit below is infallible after this point.
        let right_addr = self.alloc_record(&right)?;
        if !self.set(idx, VmArea { vm_end: addr, ..v }) {
            self.pool
                .free(&mut *self.model, right_addr)
                .map_err(|_| -12)?;
            return Err(-12);
        }
        self.insert_allocated(idx + 1, right_addr);
        Ok(idx + 1)
    }

    /// Split the VMA at slot `idx` at `addr`: trim the left
    /// record and insert the right clone (the sorted `insert`
    /// places it at `idx + 1`).
    pub fn split_vma(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
        self.split_vma_with_cap(idx, addr, MAX_VMAS)
    }

    /// End-boundary split with temporary storage for `do_munmap`.
    pub fn split_vma_above(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
        self.split_vma_with_cap(idx, addr, VMA_STORAGE_CAP)
    }

    /// Start-boundary split (`new_below=1`): prepare a new left record and
    /// keep the original backing object on the right.  Allocation and the
    /// left-record write complete before the original record or slot order is
    /// changed; a failed original write releases only the new left object.
    pub fn split_vma_below(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
        if idx >= self.map_count() {
            return Err(-22);
        }
        let object_addr = self.slots[idx].ok_or(-12)?;
        let v = self.read_record(object_addr).map_err(|_| -12)?;
        if addr <= v.vm_start || addr >= v.vm_end {
            return Err(-22);
        }
        if self.map_count() >= VMA_STORAGE_CAP {
            return Err(-12);
        }
        let left = VmArea { vm_end: addr, ..v };
        let right = VmArea {
            vm_start: addr,
            vm_pgoff: v.vm_pgoff + ((addr - v.vm_start) >> 12),
            ..v
        };
        let left_addr = self.alloc_record(&left)?;
        if !self.set(idx, right) {
            self.pool
                .free(&mut *self.model, left_addr)
                .map_err(|_| -12)?;
            return Err(-12);
        }
        self.insert_allocated(idx, left_addr);
        Ok(idx)
    }

    fn read_record(&self, addr: u64) -> Result<VmArea, SlabError> {
        let mut buf = [0u8; VMA_RECORD_LEN];
        self.pool.read_object(&*self.model, addr, &mut buf)?;
        Ok(deserialize(&buf))
    }

    fn write_record(&mut self, addr: u64, vma: &VmArea) -> Result<(), SlabError> {
        self.pool
            .write_object(&mut *self.model, addr, &serialize(vma))
    }

    /// Validate every old record and the ownership/accounting preconditions
    /// for reused writes and possible surplus frees before the first mutation.
    /// Reads use the same extent checks as writes, so a short backing window
    /// is rejected before any record or slot changes.
    fn preflight_replace_all(&self) -> Result<(), i32> {
        if VMA_RECORD_LEN > self.pool.cache.size as usize {
            return Err(-12);
        }

        let mut old_count = 0usize;
        for i in 0..VMA_STORAGE_CAP {
            let Some(addr) = self.slots[i] else {
                continue;
            };
            old_count += 1;
            for j in 0..i {
                if self.slots[j] == Some(addr) {
                    return Err(-12);
                }
            }
            let mut buf = [0u8; VMA_RECORD_LEN];
            self.pool
                .read_object(&*self.model, addr, &mut buf)
                .map_err(|_| -12)?;
            if slabmem::page_slab_of_addr(&*self.model, addr).map_err(|_| -12)?
                != self.pool.base_pfn
            {
                return Err(-12);
            }
            if self.pool.is_free(&*self.model, addr).map_err(|_| -12)? {
                return Err(-12);
            }
        }
        if (self.pool.inuse as usize) < old_count {
            return Err(-12);
        }
        Ok(())
    }

    /// Undo only fresh allocations.  This runs before any reused record is
    /// written or any surplus object is freed, so the published slots and
    /// their records remain untouched.  Reverse slot order is reverse LIFO
    /// allocation order and restores the original free-list chain.
    fn rollback_fresh_replace_all(
        &mut self,
        vmas_len: usize,
        fresh: &[Option<u64>; VMA_STORAGE_CAP],
    ) -> Result<(), i32> {
        let mut failed = false;
        for i in (0..vmas_len).rev() {
            if let Some(addr) = fresh[i] {
                if self.pool.free(&mut *self.model, addr).is_err() {
                    failed = true;
                }
            }
        }
        if failed {
            Err(-12)
        } else {
            Ok(())
        }
    }
}

pub fn serialize(vma: &VmArea) -> [u8; VMA_RECORD_LEN] {
    let mut buf = [0u8; VMA_RECORD_LEN];
    buf[0..8].copy_from_slice(&vma.vm_start.to_le_bytes());
    buf[8..16].copy_from_slice(&vma.vm_end.to_le_bytes());
    buf[16..24].copy_from_slice(&vma.vm_flags.to_le_bytes());
    buf[24..32].copy_from_slice(&vma.vm_pgoff.to_le_bytes());
    buf[32..40].copy_from_slice(&(vma.vm_file as u64).to_le_bytes());
    buf[40] = vma.allocated as u8;
    buf[41] = vma.unfaulted_anon as u8;
    buf
}

pub fn deserialize(buf: &[u8; VMA_RECORD_LEN]) -> VmArea {
    let u64_at = |o: usize| u64::from_le_bytes(buf[o..o + 8].try_into().unwrap());
    VmArea {
        vm_start: u64_at(0),
        vm_end: u64_at(8),
        vm_flags: u64_at(16),
        vm_pgoff: u64_at(24),
        vm_file: u64_at(32) as usize,
        allocated: buf[40] != 0,
        unfaulted_anon: buf[41] != 0,
    }
}

impl<'w, 'a: 'w> SlabMmStructParts<'w, 'a> {
    /// Release the backing slab to the buddy without consuming the parts.
    /// VMA slots are invalidated only after the buddy return succeeds. On a
    /// preflight failure the slots and pool remain available for repair and
    /// retry; later buddy failures remain caller-owned.
    pub fn free_mm_mut(&mut self) -> Result<(), SlabError> {
        self.pool.free_pool_mut(&mut *self.model)?;
        self.slots.fill(None);
        Ok(())
    }

    /// Consuming compatibility wrapper around [`Self::free_mm_mut`].
    /// An error consumes and drops the parts; use `free_mm_mut` when
    /// failure recovery or retry is required.
    pub fn free_mm(self) -> Result<Self, SlabError> {
        let mut this = self;
        this.free_mm_mut()?;
        Ok(this)
    }
}

impl VmaStore for SlabMmStruct<'_, '_> {
    fn map_count(&self) -> usize {
        SlabMmStruct::map_count(self)
    }
    fn task_size(&self) -> u64 {
        self.task_size
    }
    fn mmap_base(&self) -> u64 {
        self.mmap_base
    }
    fn add_locked_vm(&mut self, delta: i64) {
        if delta >= 0 {
            self.locked_vm = self.locked_vm.saturating_add(delta as u64);
        } else {
            self.locked_vm = self.locked_vm.saturating_sub((-delta) as u64);
        }
    }
    fn find_vma(&self, addr: u64) -> Option<VmArea> {
        SlabMmStruct::find_vma(self, addr)
    }
    fn try_find_vma(&self, addr: u64) -> Result<Option<VmArea>, i32> {
        for slot in self.slots.iter().flatten() {
            let vma = self.read_record(*slot).map_err(|_| -12)?;
            if vma.vm_end > addr {
                return Ok(Some(vma));
            }
        }
        Ok(None)
    }
    fn get(&self, idx: usize) -> Option<VmArea> {
        SlabMmStruct::get(self, idx)
    }
    fn try_get(&self, idx: usize) -> Result<Option<VmArea>, i32> {
        if idx >= self.map_count() {
            return Ok(None);
        }
        let addr = self.slots[idx].ok_or(-12)?;
        self.read_record(addr).map(Some).map_err(|_| -12)
    }
    fn try_merge_adjacent(&mut self) -> Result<(), i32> {
        self.try_merge_adjacent_range(0, u64::MAX)
    }
    fn try_merge_adjacent_range(&mut self, start: u64, end: u64) -> Result<(), i32> {
        let mut i = 0;
        while i + 1 < self.map_count() {
            let (Some(a), Some(b)) = (self.try_get(i)?, self.try_get(i + 1)?) else {
                i += 1;
                continue;
            };
            if a.vm_start < end
                && start < b.vm_end
                && a.vm_end == b.vm_start
                && vma_flags_mergeable(a.vm_flags, b.vm_flags)
                && a.vm_file == b.vm_file
                && a.vm_flags & VM_SPECIAL == 0
                && a.vm_pgoff + ((a.vm_end - a.vm_start) >> 12) == b.vm_pgoff
            {
                if !self.set(
                    i,
                    VmArea {
                        vm_end: b.vm_end,
                        vm_flags: vma_merged_flags(a.vm_flags, b.vm_flags),
                        unfaulted_anon: a.unfaulted_anon && b.unfaulted_anon,
                        ..a
                    },
                ) {
                    return Err(-12);
                }
                if !self.remove_at(i + 1) {
                    self.rollback_record(i, a)?;
                    return Err(-12);
                }
            } else {
                i += 1;
            }
        }
        Ok(())
    }
    fn set(&mut self, idx: usize, vma: VmArea) -> bool {
        SlabMmStruct::set(self, idx, vma)
    }
    fn remove_at(&mut self, idx: usize) -> bool {
        SlabMmStruct::remove_at(self, idx)
    }
    fn split_vma(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
        SlabMmStruct::split_vma(self, idx, addr)
    }
    fn split_vma_above(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
        SlabMmStruct::split_vma_above(self, idx, addr)
    }
    fn split_vma_below(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
        SlabMmStruct::split_vma_below(self, idx, addr)
    }
    fn detached_record(&self, idx: usize) -> Result<DetachedVma, i32> {
        if idx >= self.map_count() {
            return Err(-12);
        }
        let addr = self.slots[idx].ok_or(-12)?;
        let vma = self.read_record(addr).map_err(|_| -12)?;
        Ok(DetachedVma {
            vma,
            address: Some(addr),
            slot: idx,
            remaining: 0,
        })
    }
    fn validate_detached(&self, idx: usize, expected: &DetachedVma) -> Result<(), i32> {
        if idx >= self.map_count() {
            return Err(-12);
        }
        let addr = self.slots[idx].ok_or(-12)?;
        if expected.address != Some(addr) {
            return Err(-12);
        }
        if self.read_record(addr).map_err(|_| -12)? != expected.vma {
            return Err(-12);
        }
        if slabmem::page_slab_of_addr(&*self.model, addr).map_err(|_| -12)? != self.pool.base_pfn {
            return Err(-12);
        }
        if self.pool.is_free(&*self.model, addr).map_err(|_| -12)? {
            return Err(-12);
        }
        if (self.pool.inuse as usize) < expected.remaining {
            return Err(-12);
        }
        Ok(())
    }
    fn brk(&self) -> u64 {
        self.brk
    }
    fn set_brk(&mut self, brk: u64) {
        self.brk = brk;
    }
    fn start_brk(&self) -> u64 {
        self.start_brk
    }
    fn locked_vm(&self) -> u64 {
        self.locked_vm
    }
    fn find_vma_intersection(&self, start: u64, end: u64) -> Option<usize> {
        SlabMmStruct::find_vma_intersection(self, start, end)
    }
    fn try_find_vma_intersection(&self, start: u64, end: u64) -> Result<Option<usize>, i32> {
        for (i, slot) in self.slots.iter().enumerate() {
            let Some(addr) = slot else {
                continue;
            };
            let vma = self.read_record(*addr).map_err(|_| -12)?;
            if vma.vm_start < end && start < vma.vm_end {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }
    fn for_each_vma(&self, f: &mut dyn FnMut(&VmArea)) {
        for slot in self.slots.iter().flatten() {
            if let Ok(vma) = self.read_record(*slot) {
                f(&vma);
            }
        }
    }
    fn try_for_each_vma(&self, f: &mut dyn FnMut(&VmArea)) -> Result<(), i32> {
        for slot in self.slots.iter().flatten() {
            let vma = self.read_record(*slot).map_err(|_| -12)?;
            f(&vma);
        }
        Ok(())
    }
    fn insert_mapping(&mut self, vma: VmArea, exclude: Option<u64>) -> Result<u64, i32> {
        if !super::merge_new_range(self, vma, exclude)? {
            self.insert(vma)?;
        }
        Ok(vma.vm_start)
    }
    fn replace_mapping(&mut self, vma: VmArea, targets: &[Option<DetachedVma>]) -> Result<(), i32> {
        let pos = targets.first().and_then(Option::as_ref).ok_or(-12)?.slot;
        let after = pos.checked_add(targets.len()).ok_or(-12)?;
        if after > self.map_count() {
            return Err(-12);
        }
        let left = pos > 0
            && self
                .try_get(pos - 1)?
                .is_some_and(|v| super::can_join(v, vma));
        let right = self
            .try_get(after)?
            .is_some_and(|v| super::can_join(vma, v));
        if left || right {
            super::release_targets(self, targets)?;
            return self.insert_mapping(vma, None).map(|_| ());
        }

        // __mmap_setup has already cleared PTEs and closed the old VMAs.
        // __mmap_new_vma still competes with them for pool space. On
        // failure vms_abort_munmap_vmas leaves a gap, even after splits.
        // Boundary splits can borrow temporary slots. Like insert(), a
        // non-merging replacement needs one permanent slot after detach.
        let fresh = if self.map_count() - targets.len() >= MAX_VMAS {
            Err(-12)
        } else {
            self.alloc_record(&vma)
        };
        if let Err(error) = super::release_targets(self, targets) {
            if let Ok(addr) = fresh {
                self.pool.free(self.model, addr).map_err(|_| -12)?;
            }
            return Err(error);
        }
        self.insert_allocated(pos, fresh?);
        Ok(())
    }
    fn replace_all(&mut self, vmas: &[VmArea]) -> Result<(), i32> {
        if vmas.len() > MAX_VMAS {
            return Err(-12);
        }

        // Preflight every old record and the ownership/accounting conditions
        // for reused writes and surplus frees before the first mutation.  The
        // fresh array is only 64 addresses and doubles as the allocation undo
        // log; no multi-KiB record table is needed on stack.
        self.preflight_replace_all()?;
        let mut fresh = [None; VMA_STORAGE_CAP];
        let mut allocation_failed = false;

        // Allocate and initialize every fresh record before touching a reused
        // record.  alloc_write restores its own fields on failure; earlier
        // fresh allocations are undone in reverse LIFO order below.
        for (i, vma) in vmas.iter().enumerate() {
            if self.slots[i].is_some() {
                continue;
            }
            match self.pool.alloc_write(&mut *self.model, &serialize(vma)) {
                Ok(addr) => fresh[i] = Some(addr),
                Err(_) => {
                    allocation_failed = true;
                    break;
                }
            }
        }
        if allocation_failed {
            self.rollback_fresh_replace_all(vmas.len(), &fresh)?;
            return Err(-12);
        }

        // The exclusive model borrow and the preflight prove that these
        // operations cannot fail: all old record extents were readable, the
        // slots are distinct and allocated, and there is enough inuse
        // accounting for every surplus free.  Fresh allocations have already
        // completed through the pool's owning free list.  Keep the same
        // fail-loud-after-preflight rule as init_slab rather than returning
        // after a partially applied swap.
        for (i, vma) in vmas.iter().enumerate() {
            let Some(addr) = self.slots[i] else {
                continue;
            };
            self.pool
                .write_object(&mut *self.model, addr, &serialize(vma))
                .expect("preflighted VMA record write");
        }
        for i in vmas.len()..VMA_STORAGE_CAP {
            let Some(addr) = self.slots[i] else {
                continue;
            };
            self.pool
                .free(&mut *self.model, addr)
                .expect("preflighted VMA surplus free");
        }

        // Publish the dense sorted map only after every fallible preparation
        // and checked cleanup has completed.  Reused slots stay in place;
        // fresh slots take their allocated addresses and surplus slots clear.
        for (i, (slot, fresh_addr)) in self.slots.iter_mut().zip(fresh.iter()).enumerate() {
            if i >= vmas.len() {
                *slot = None;
            } else if slot.is_none() {
                *slot = *fresh_addr;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod checked_read_tests {
    extern crate std;

    use super::*;
    use crate::{do_munmap, VM_READ};
    use buddy::{
        zone_spans, BuddyObjModel, MemmapSpan, PageArena, SectionTable, MIGRATE_UNMOVABLE,
        NR_SECTION_ROOTS, SECTION_MAP_SIZE, ZONE_DMA,
    };
    use memblock::RegionList;
    use slub::cache::KmemCache;
    use slub::geometry::KmemCacheOrderObjects;
    use slub::gfp;
    use slub::slab::{NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};
    use std::{boxed::Box, vec};

    const ZONE_BASE: u64 = 0x3000_0000_0000;
    const SECTION_BYTES: usize = SECTION_MAP_SIZE as usize;

    #[repr(align(2097152))]
    struct AlignedSection([u8; SECTION_BYTES]);

    fn page_window() -> buddy::PageData<'static> {
        buddy::PageData::new(0, Box::leak(vec![0u8; 8 << 20].into_boxed_slice()))
    }

    fn sparse_backing(memory: &RegionList) -> SectionTable<'static> {
        let roots = Box::leak(vec![0u64; NR_SECTION_ROOTS].into_boxed_slice());
        let memmaps = Box::leak(vec![MemmapSpan::ZERO; 64].into_boxed_slice());
        let mut table = SectionTable::new(roots, memmaps);
        let mut alloc = move |size: u64, align: u64, _min: u64| -> u64 {
            assert!(size as usize <= SECTION_BYTES);
            assert!(align <= 2 * 1024 * 1024);
            let buffer = Box::leak(Box::new(AlignedSection([0; SECTION_BYTES])));
            buffer.0.as_mut_ptr() as u64
        };
        table
            .memblocks_present(memory, &mut alloc)
            .expect("memblocks_present");
        table.sparse_init(memory, &mut alloc).expect("sparse_init");
        table
    }

    fn seeded_model() -> BuddyObjModel<'static> {
        let mut memory = RegionList::new();
        memory.add(0, 256 << 20).unwrap();
        let spans = zone_spans(&memory, 0x10000);
        let arena = PageArena::new(sparse_backing(&memory));
        let mut model = BuddyObjModel::new(ZONE_BASE, arena, page_window(), &spans, false);
        model.memmap_init(&memory, 0x10000).unwrap();
        model
            .memmap_init_reserved_pages(&RegionList::new(), 0x10000)
            .unwrap();
        model
    }

    fn cache() -> KmemCache {
        let mut cache = KmemCache::new_zero();
        cache.name = "vma";
        cache.object_size = 64;
        cache.size = 64;
        cache.offset = 32;
        cache.allocflags = gfp::GFP_COMP;
        cache.oo = KmemCacheOrderObjects { x: 1 };
        cache.min = cache.oo;
        cache
    }

    fn vma() -> VmArea {
        VmArea {
            vm_start: 0x1000,
            vm_end: 0x5000,
            vm_flags: VM_READ,
            vm_pgoff: 0,
            vm_file: 0,
            allocated: true,
            unfaulted_anon: false,
        }
    }

    #[test]
    fn fixed_replacement_matrix() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                for interior in 0..=1 {
                    for fail in 0..=1 {
                        let mut model = seeded_model();
                        model
                            .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 900)
                            .unwrap();
                        let mut backed = cache();
                        backed.oo.x = 2 + 2 * interior - fail;
                        let mut mm = SlabMmStruct::new(
                            &mut model,
                            &[ZONE_DMA],
                            0,
                            &backed,
                            0,
                            gfp::GFP_ALLOWED_MASK_BOOT,
                            SLAB_ALLOC_DEFAULT,
                            NUMA_NO_NODE,
                        )
                        .unwrap();

                        let flags = crate::MAP_PRIVATE | crate::MAP_ANONYMOUS | crate::MAP_FIXED;
                        crate::do_mmap(
                            &mut mm,
                            0,
                            0x1000,
                            0x3000,
                            crate::PROT_READ,
                            flags | crate::MAP_LOCKED,
                            0,
                            crate::DEFAULT_MAX_MAP_COUNT,
                            false,
                        )
                        .unwrap();
                        let old = mm.slots[0];
                        let (start, len) = if interior == 1 {
                            (0x2000, 0x1000)
                        } else {
                            (0x1000, 0x3000)
                        };
                        let ret = crate::do_mmap(
                            &mut mm,
                            0,
                            start,
                            len,
                            crate::PROT_WRITE,
                            flags,
                            0,
                            crate::DEFAULT_MAX_MAP_COUNT,
                            false,
                        );
                        std::print!(
                            "fixed interior={interior} fail={fail} ret={} count={} locked={}",
                            ret.map_or_else(i64::from, |addr| addr as i64),
                            mm.map_count(),
                            mm.locked_vm
                        );
                        for i in 0..mm.map_count() {
                            let v = mm.get(i).unwrap();
                            std::print!(
                                " {},{},{},{},{}",
                                v.vm_start,
                                v.vm_end,
                                v.vm_pgoff,
                                u8::from(mm.slots[i] == old),
                                u8::from(v.vm_flags & crate::VM_LOCKED != 0)
                            );
                        }
                        std::println!();
                        assert_eq!(ret, if fail == 1 { Err(-12) } else { Ok(start) });
                        assert_eq!(mm.map_count(), (1 + 2 * interior - fail) as usize);
                        assert_eq!(mm.pool.inuse as usize, mm.map_count());
                        assert!(!mm.slots.contains(&old));
                        assert_eq!(mm.locked_vm, 2 * interior as u64);
                        assert_eq!(
                            mm.find_vma_intersection(start, start + len).is_some(),
                            fail == 0
                        );
                        if fail == 1 {
                            // The released target is available on retry.
                            assert_eq!(
                                crate::do_mmap(
                                    &mut mm,
                                    0,
                                    start,
                                    len,
                                    crate::PROT_WRITE,
                                    flags,
                                    0,
                                    crate::DEFAULT_MAX_MAP_COUNT,
                                    false
                                ),
                                Ok(start)
                            );
                            assert_eq!(mm.slots[interior as usize], old);
                        }
                        if interior == 1 {
                            // Both outer neighbors can absorb the replacement
                            // even when all three objects are occupied.
                            let left = mm.slots[0];
                            assert_eq!(
                                crate::do_mmap(
                                    &mut mm,
                                    0,
                                    start,
                                    len,
                                    crate::PROT_READ,
                                    flags | crate::MAP_LOCKED,
                                    0,
                                    crate::DEFAULT_MAX_MAP_COUNT,
                                    false
                                ),
                                Ok(start)
                            );
                            assert_eq!(mm.map_count(), 1);
                            assert_eq!(mm.slots[0], left);
                            assert_eq!(mm.locked_vm, 3);
                            assert_eq!(mm.pool.inuse, 1);
                        }
                        do_munmap(&mut mm, 0x1000, 0x3000).unwrap();
                        assert_eq!(mm.pool.inuse, 0);
                        assert_eq!(mm.locked_vm, 0);
                    }
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn remap_growth_matrix() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let mut model = seeded_model();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 900)
                    .unwrap();
                let mut backed = cache();
                backed.oo.x = 2;
                let mut mm = SlabMmStruct::new(
                    &mut model,
                    &[ZONE_DMA],
                    0,
                    &backed,
                    0,
                    gfp::GFP_ALLOWED_MASK_BOOT,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .unwrap();

                for delta in [0x1000, 0x2000] {
                    for writable in [false, true] {
                        let flags =
                            crate::MAP_PRIVATE | crate::MAP_ANONYMOUS | crate::MAP_FIXED | crate::MAP_LOCKED;
                        let extra = if writable { crate::PROT_WRITE } else { 0 };
                        for (addr, len, prot) in [
                            (0x1000, 0x2000, crate::PROT_READ),
                            (0x5000, 0x1000, crate::PROT_READ | extra),
                        ] {
                            crate::do_mmap(
                                &mut mm,
                                0,
                                addr,
                                len,
                                prot,
                                flags,
                                0,
                                crate::DEFAULT_MAX_MAP_COUNT,
                                false,
                            )
                            .unwrap();
                        }
                        let slots = mm.slots;
                        let left = mm.get(0).unwrap();
                        let right = mm.get(1).unwrap();
                        let grow = |mm: &mut SlabMmStruct<'_, '_>| {
                            crate::do_mremap(mm, 0x2000, 0x1000, 0x1000 + delta, 0, 0)
                        };
                        let merge = delta == 0x2000 && !writable;
                        if merge {
                            mm.pool.inuse = 0;
                            let result = grow(&mut mm);
                            mm.pool.inuse = 2;
                            assert_eq!(result, Err(-12));
                            assert_eq!(mm.slots, slots);
                            assert_eq!(mm.get(0), Some(left));
                            assert_eq!(mm.get(1), Some(right));
                            assert_eq!(mm.locked_vm, 3);
                        }
                        assert_eq!(grow(&mut mm), Ok(0x2000));
                        let v = mm.get(0).unwrap();
                        std::println!(
                            "growth delta={delta} writable={} count={} locked={} same={} end={} offset={}",
                            u8::from(writable),
                            mm.map_count(),
                            mm.locked_vm,
                            u8::from(mm.slots[0] == slots[0]),
                            v.vm_end,
                            v.vm_pgoff
                        );
                        assert_eq!(mm.slots[0], slots[0]);
                        assert_eq!(v.vm_end, if merge { 0x6000 } else { 0x3000 + delta });
                        assert_eq!(mm.map_count(), if merge { 1 } else { 2 });
                        assert_eq!(mm.pool.inuse as usize, mm.map_count());
                        assert_eq!(mm.locked_vm, 3 + (delta >> 12));
                        if !merge {
                            assert_eq!(mm.get(1), Some(right));
                        }
                        do_munmap(&mut mm, 0x1000, 0x5000).unwrap();
                        assert_eq!(mm.pool.inuse, 0);
                        assert_eq!(mm.locked_vm, 0);
                    }
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn anonymous_copy_matrix() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let mut model = seeded_model();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 900)
                    .unwrap();
                let mut backed = cache();
                backed.oo.x = 3;
                let mut mm = SlabMmStruct::new(
                    &mut model,
                    &[ZONE_DMA],
                    0,
                    &backed,
                    0,
                    gfp::GFP_ALLOWED_MASK_BOOT,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .unwrap();

                for keep in [false, true] {
                    for target in [0x2000, 0x4000, 0x9000] {
                        let flags = crate::MAP_PRIVATE | crate::MAP_ANONYMOUS | crate::MAP_FIXED;
                        crate::do_mmap(
                            &mut mm,
                            0,
                            0x3000,
                            0x1000,
                            crate::PROT_READ,
                            flags,
                            0,
                            crate::DEFAULT_MAX_MAP_COUNT,
                            false,
                        )
                        .unwrap();
                        let orig = mm.slots[0];
                        let v = mm.get(0).unwrap();
                        assert!(v.unfaulted_anon);
                        assert_eq!(v.vm_pgoff, 3);
                        assert_eq!(
                            crate::do_mmap(
                                &mut mm,
                                0,
                                0x3000,
                                0x1000,
                                crate::PROT_READ,
                                flags & !crate::MAP_PRIVATE,
                                0,
                                crate::DEFAULT_MAX_MAP_COUNT,
                                false
                            ),
                            Err(-22)
                        );
                        assert_eq!(mm.get(0), Some(v));
                        assert_eq!(mm.slots[0], orig);
                        crate::copy_vma(&mut mm, v, 0x3000, target, 0x1000, keep).unwrap();
                        let i = mm
                            .try_find_vma_intersection(target, target + 0x1000)
                            .unwrap()
                            .unwrap();
                        let dest = mm.get(i).unwrap();
                        let same = mm.slots[i] == orig;
                        std::println!(
                            "anonymous keep={} target={target} same={} start={} end={} offset={}",
                            u8::from(keep),
                            u8::from(same),
                            dest.vm_start,
                            dest.vm_end,
                            dest.vm_pgoff
                        );
                        assert_eq!(same, !keep && target != 0x9000);
                        assert_eq!(mm.map_count(), if same { 1 } else { 2 });
                        assert_eq!(dest.vm_pgoff, dest.vm_start >> crate::PAGE_SHIFT);
                        assert!(dest.unfaulted_anon);
                        if !same {
                            assert_eq!(mm.get(1 - i), Some(v));
                        }
                        do_munmap(&mut mm, 0x2000, 0x8000).unwrap();
                        assert_eq!(mm.pool.inuse, 0);
                    }
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn do_munmap_propagates_backing_read_failure() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let mut model = seeded_model();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 900)
                    .unwrap();
                let mut mm = SlabMmStruct::new(
                    &mut model,
                    &[ZONE_DMA],
                    0,
                    &cache(),
                    0,
                    gfp::GFP_ALLOWED_MASK_BOOT,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .unwrap();
                let original = vma();
                mm.insert(original).unwrap();
                let base = mm.pool.base_pfn;
                let short = buddy::PageData::new(base, Box::leak(vec![0u8; 40].into_boxed_slice()));
                let original_window = core::mem::replace(&mut mm.model.page_data, short);
                let result = do_munmap(&mut mm, 0x3000, 0x1000);
                mm.model.page_data = original_window;
                assert_eq!(result, Err(-12));
                assert_eq!(mm.get(0), Some(original));
                assert_eq!(mm.map_count(), 1);
                assert!(mm.unmap(0));
                assert_eq!(mm.insert(original), Ok(0));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn do_mremap_propagates_backing_read_failure() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let mut model = seeded_model();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 901)
                    .unwrap();
                let mut mm = SlabMmStruct::new(
                    &mut model,
                    &[ZONE_DMA],
                    0,
                    &cache(),
                    0,
                    gfp::GFP_ALLOWED_MASK_BOOT,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .unwrap();
                let original = vma();
                mm.insert(original).unwrap();
                let base = mm.pool.base_pfn;
                let short = buddy::PageData::new(base, Box::leak(vec![0u8; 40].into_boxed_slice()));
                let original_window = core::mem::replace(&mut mm.model.page_data, short);
                let result = crate::do_mremap(&mut mm, 0x1000, 0x1000, 0x2000, 0, 0);
                mm.model.page_data = original_window;
                assert_eq!(result, Err(-12));
                assert_eq!(mm.get(0), Some(original));
                assert_eq!(mm.map_count(), 1);
                assert!(mm.unmap(0));
                assert_eq!(mm.insert(original), Ok(0));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn do_madvise_read_failure_prevents_mutation() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let mut model = seeded_model();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 903)
                    .unwrap();
                let mut cache = cache();
                cache.oo = KmemCacheOrderObjects { x: 2 };
                cache.min = cache.oo;
                let mut mm = SlabMmStruct::new(
                    &mut model,
                    &[ZONE_DMA],
                    0,
                    &cache,
                    0,
                    gfp::GFP_ALLOWED_MASK_BOOT,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .unwrap();
                let first = vma();
                let mut second = first;
                second.vm_start = 0x5000;
                second.vm_end = 0x9000;
                mm.insert(second).unwrap();
                mm.insert(first).unwrap();
                let base = mm.pool.base_pfn;
                let base_addr = base << 12;
                let original_bytes = mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec();
                let short_bytes = Box::leak(vec![0u8; 64].into_boxed_slice());
                short_bytes.copy_from_slice(&original_bytes);
                let short = buddy::PageData::new(base, short_bytes);
                let original_window = core::mem::replace(&mut mm.model.page_data, short);
                let result = crate::do_madvise(&mut mm, 0x3000, 0x6000, crate::MADV_DONTFORK);
                let second_flags = mm.get(1).map(|v| v.vm_flags);
                mm.model.page_data = original_window;
                assert_eq!(result, Err(-12));
                assert_eq!(second_flags, Some(second.vm_flags));
                assert_eq!(mm.get(0), Some(first));
                assert_eq!(mm.get(1), Some(second));
                assert_eq!(mm.map_count(), 2);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn mmap_noreplace_read_failure_preserves_records() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(short: bool, seed: u64, direct: bool) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::vm_flags_from(
                        crate::PROT_READ,
                        crate::MAP_PRIVATE | crate::MAP_ANONYMOUS,
                    );
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: flags,
                        vm_pgoff: 0,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x2000,
                        vm_end: 0x3000,
                        vm_flags: flags,
                        vm_pgoff: 1,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    let base = mm.pool.base_pfn;
                    let base_addr = base << 12;
                    let mut addresses = [mm.slots[0].unwrap(), mm.slots[1].unwrap()];
                    addresses.sort();
                    let (low, high) = (addresses[0], addresses[1]);
                    assert_eq!(low, base_addr);
                    assert_eq!(high, base_addr + 64);
                    // A is readable in the first object; B is in the object
                    // hidden by the short window below.
                    mm.slots[0] = Some(low);
                    mm.slots[1] = Some(high);
                    mm.write_record(low, &a).unwrap();
                    mm.write_record(high, &b).unwrap();
                    let original_window = if short {
                        let bytes = mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec();
                        let short_bytes = Box::leak(vec![0u8; 64].into_boxed_slice());
                        short_bytes.copy_from_slice(&bytes);
                        let short = buddy::PageData::new(base, short_bytes);
                        Some(core::mem::replace(&mut mm.model.page_data, short))
                    } else {
                        None
                    };
                    let result = if direct {
                        mm.insert_region(0x2000, 0x3000, flags, 1, 0)
                    } else {
                        crate::do_mmap(
                            &mut mm,
                            0,
                            0x2000,
                            0x1000,
                            crate::PROT_READ,
                            crate::MAP_FIXED_NOREPLACE | crate::MAP_PRIVATE | crate::MAP_ANONYMOUS,
                            1,
                            crate::DEFAULT_MAX_MAP_COUNT,
                            false,
                        )
                    };
                    let a_after = mm.get(0);
                    let b_after = mm.get(1);
                    if let Some(window) = original_window {
                        mm.model.page_data = window;
                    }
                    std::println!(
                        "short={short} direct={direct} result={result:?} a_after={a_after:?}"
                    );
                    if short {
                        assert_eq!(result, Err(-12));
                        assert!(b_after.is_none());
                    } else {
                        assert_eq!(result, Err(-17));
                        assert_eq!(b_after, Some(b));
                    }
                    assert_eq!(a_after, Some(a));
                    assert_eq!(mm.get(0), Some(a));
                    assert_eq!(mm.get(1), Some(b));
                    assert_eq!(mm.map_count(), 2);
                }
                run(false, 904, false);
                run(true, 905, false);
                run(true, 906, true);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn mprotect_read_failure_preserves_records() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(short: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::vm_flags_from(
                        crate::PROT_READ,
                        crate::MAP_PRIVATE | crate::MAP_ANONYMOUS,
                    );
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: flags,
                        vm_pgoff: 0,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x2000,
                        vm_end: 0x3000,
                        vm_flags: flags | crate::VM_RAND_READ,
                        vm_pgoff: 1,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    let base = mm.pool.base_pfn;
                    let base_addr = base << 12;
                    let mut addresses = [mm.slots[0].unwrap(), mm.slots[1].unwrap()];
                    addresses.sort();
                    let (low, high) = (addresses[0], addresses[1]);
                    assert_eq!(low, base_addr);
                    assert_eq!(high, base_addr + 64);
                    mm.slots[0] = Some(low);
                    mm.slots[1] = Some(high);
                    mm.write_record(low, &a).unwrap();
                    mm.write_record(high, &b).unwrap();
                    let original_window = if short {
                        let bytes = mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec();
                        let short_bytes = Box::leak(vec![0u8; 64].into_boxed_slice());
                        short_bytes.copy_from_slice(&bytes);
                        let short = buddy::PageData::new(base, short_bytes);
                        Some(core::mem::replace(&mut mm.model.page_data, short))
                    } else {
                        None
                    };
                    let result = crate::do_mprotect(
                        &mut mm,
                        0x1000,
                        0x2000,
                        crate::PROT_WRITE,
                        false,
                    );
                    let a_after = mm.get(0);
                    let b_after = mm.get(1);
                    let updated_a = if short {
                        Some(mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec())
                    } else {
                        None
                    };
                    if let Some(window) = original_window {
                        mm.model.page_data = window;
                        mm.model
                            .page_data
                            .write_bytes(base_addr, updated_a.as_ref().unwrap())
                            .unwrap();
                    }
                    std::println!(
                        "short={short} result={result:?} a_after={a_after:?} final_a={:?} final_b={:?}",
                        mm.get(0),
                        mm.get(1)
                    );
                    if short {
                        assert_eq!(result, Err(-12));
                        assert!(b_after.is_none());
                        assert_eq!(a_after, Some(a));
                        assert_eq!(mm.get(0), Some(a));
                        assert_eq!(mm.get(1), Some(b));
                    } else {
                        assert_eq!(result, Ok(()));
                        assert_eq!(
                            a_after.unwrap().vm_flags & crate::VM_ACCESS_FLAGS,
                            crate::VM_WRITE
                        );
                        assert_eq!(
                            b_after.unwrap().vm_flags & crate::VM_ACCESS_FLAGS,
                            crate::VM_WRITE
                        );
                        assert_eq!(
                            mm.get(0).unwrap().vm_flags & crate::VM_ACCESS_FLAGS,
                            crate::VM_WRITE
                        );
                        assert_eq!(
                            mm.get(1).unwrap().vm_flags & crate::VM_ACCESS_FLAGS,
                            crate::VM_WRITE
                        );
                        assert_ne!(mm.get(1).unwrap().vm_flags & crate::VM_RAND_READ, 0);
                    }
                    assert_eq!(mm.map_count(), 2);
                }
                run(false, 909);
                run(true, 910);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn brk_read_failure_preserves_guard_and_records() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(short: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::vm_flags_from(
                        crate::PROT_READ,
                        crate::MAP_PRIVATE | crate::MAP_ANONYMOUS,
                    );
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: flags,
                        vm_pgoff: 0,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x3000,
                        vm_end: 0x4000,
                        vm_flags: flags | crate::VM_RAND_READ,
                        vm_pgoff: 1,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    mm.brk = 0x2000;
                    mm.start_brk = 0x1000;
                    let base = mm.pool.base_pfn;
                    let base_addr = base << 12;
                    let mut addresses = [mm.slots[0].unwrap(), mm.slots[1].unwrap()];
                    addresses.sort();
                    let (low, high) = (addresses[0], addresses[1]);
                    assert_eq!(low, base_addr);
                    assert_eq!(high, base_addr + 64);
                    mm.slots[0] = Some(low);
                    mm.slots[1] = Some(high);
                    mm.write_record(low, &a).unwrap();
                    mm.write_record(high, &b).unwrap();
                    let original_window = if short {
                        let bytes = mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec();
                        let short_bytes = Box::leak(vec![0u8; 64].into_boxed_slice());
                        short_bytes.copy_from_slice(&bytes);
                        let short = buddy::PageData::new(base, short_bytes);
                        Some(core::mem::replace(&mut mm.model.page_data, short))
                    } else {
                        None
                    };
                    let result = crate::do_brk(&mut mm, 0x3000, crate::DEFAULT_MAX_MAP_COUNT);
                    let a_after = mm.get(0);
                    let b_after = mm.get(1);
                    let brk_after = mm.brk;
                    let updated_a = if short {
                        Some(mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec())
                    } else {
                        None
                    };
                    if let Some(window) = original_window {
                        mm.model.page_data = window;
                        mm.model
                            .page_data
                            .write_bytes(base_addr, updated_a.as_ref().unwrap())
                            .unwrap();
                    }
                    std::println!(
                        "short={short} result={result:#x} brk_after={brk_after:#x} a_after={a_after:?} final_a={:?} final_b={:?}",
                        mm.get(0),
                        mm.get(1)
                    );
                    assert_eq!(result, 0x2000);
                    assert_eq!(brk_after, 0x2000);
                    assert_eq!(a_after, Some(a));
                    if short {
                        assert!(b_after.is_none());
                    } else {
                        assert_eq!(b_after, Some(b));
                    }
                    assert_eq!(mm.get(0), Some(a));
                    assert_eq!(mm.get(1), Some(b));
                    assert_eq!(mm.map_count(), 2);
                }
                run(false, 913);
                run(true, 914);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn mlock_read_failure_preserves_records_and_accounting() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(short: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::vm_flags_from(
                        crate::PROT_READ,
                        crate::MAP_PRIVATE | crate::MAP_ANONYMOUS,
                    );
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: flags,
                        vm_pgoff: 0,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x2000,
                        vm_end: 0x3000,
                        vm_flags: flags | crate::VM_RAND_READ,
                        vm_pgoff: 1,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    let base = mm.pool.base_pfn;
                    let base_addr = base << 12;
                    let mut addresses = [mm.slots[0].unwrap(), mm.slots[1].unwrap()];
                    addresses.sort();
                    let (low, high) = (addresses[0], addresses[1]);
                    assert_eq!(low, base_addr);
                    assert_eq!(high, base_addr + 64);
                    mm.slots[0] = Some(low);
                    mm.slots[1] = Some(high);
                    mm.write_record(low, &a).unwrap();
                    mm.write_record(high, &b).unwrap();
                    let original_window = if short {
                        let bytes = mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec();
                        let short_bytes = Box::leak(vec![0u8; 64].into_boxed_slice());
                        short_bytes.copy_from_slice(&bytes);
                        let short = buddy::PageData::new(base, short_bytes);
                        Some(core::mem::replace(&mut mm.model.page_data, short))
                    } else {
                        None
                    };
                    let result = crate::do_mlock(
                        &mut mm,
                        0x1000,
                        0x2000,
                        true,
                        1024,
                        false,
                        true,
                    );
                    let a_after = mm.get(0);
                    let b_after = mm.get(1);
                    let locked_after = mm.locked_vm;
                    let updated_a = if short {
                        Some(mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec())
                    } else {
                        None
                    };
                    if let Some(window) = original_window {
                        mm.model.page_data = window;
                        mm.model
                            .page_data
                            .write_bytes(base_addr, updated_a.as_ref().unwrap())
                            .unwrap();
                    }
                    std::println!(
                        "short={short} result={result:?} locked_after={locked_after} a_after={a_after:?} final_a={:?} final_b={:?}",
                        mm.get(0),
                        mm.get(1)
                    );
                    if short {
                        assert_eq!(result, Err(-12));
                        assert_eq!(locked_after, 0);
                        assert!(b_after.is_none());
                        assert_eq!(a_after, Some(a));
                        assert_eq!(mm.get(0), Some(a));
                        assert_eq!(mm.get(1), Some(b));
                    } else {
                        assert_eq!(result, Ok(()));
                        assert_eq!(locked_after, 2);
                        assert_eq!(
                            a_after.unwrap().vm_flags & crate::VM_LOCKED,
                            crate::VM_LOCKED
                        );
                        assert_eq!(
                            b_after.unwrap().vm_flags & crate::VM_LOCKED,
                            crate::VM_LOCKED
                        );
                        assert_eq!(
                            mm.get(0).unwrap().vm_flags & crate::VM_LOCKED,
                            crate::VM_LOCKED
                        );
                        assert_eq!(
                            mm.get(1).unwrap().vm_flags & crate::VM_LOCKED,
                            crate::VM_LOCKED
                        );
                        assert_ne!(mm.get(1).unwrap().vm_flags & crate::VM_RAND_READ, 0);
                    }
                    assert_eq!(mm.map_count(), 2);
                }
                run(false, 917);
                run(true, 918);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn unmapped_area_read_failure_returns_none() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(short: bool, seed: u64, area_32bit: bool) -> Option<u64> {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::vm_flags_from(
                        crate::PROT_READ,
                        crate::MAP_PRIVATE | crate::MAP_ANONYMOUS,
                    );
                    let base = if area_32bit {
                        crate::MAP_32BIT_BEGIN
                    } else {
                        0x1000
                    };
                    let a = VmArea {
                        vm_start: base,
                        vm_end: base + 0x1000,
                        vm_flags: flags,
                        vm_pgoff: 0,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: base + 0x2000,
                        vm_end: base + 0x3000,
                        vm_flags: flags,
                        vm_pgoff: 1,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    let pool_base = mm.pool.base_pfn;
                    let base_addr = pool_base << 12;
                    let mut addresses = [mm.slots[0].unwrap(), mm.slots[1].unwrap()];
                    addresses.sort();
                    let (low, high) = (addresses[0], addresses[1]);
                    assert_eq!(low, base_addr);
                    assert_eq!(high, base_addr + 64);
                    // Keep slot order by vm_start, but put A in the object
                    // hidden by the short window and B in the readable object.
                    mm.slots[0] = Some(high);
                    mm.slots[1] = Some(low);
                    mm.write_record(high, &a).unwrap();
                    mm.write_record(low, &b).unwrap();
                    let original_window = if short {
                        let bytes = mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec();
                        let short_bytes = Box::leak(vec![0u8; 64].into_boxed_slice());
                        short_bytes.copy_from_slice(&bytes);
                        let short = buddy::PageData::new(pool_base, short_bytes);
                        Some(core::mem::replace(&mut mm.model.page_data, short))
                    } else {
                        None
                    };
                    let result = if area_32bit {
                        crate::get_unmapped_area_32bit(&mm, 0x1000)
                    } else {
                        crate::get_unmapped_area(&mm, base, 0x1000)
                    };
                    if let Some(window) = original_window {
                        mm.model.page_data = window;
                    }
                    std::println!("short={short} area_32bit={area_32bit} result={result:?}");
                    result
                }
                let normal_control = run(false, 921, false);
                let normal_short = run(true, 922, false);
                let wide_control = run(false, 923, true);
                let wide_short = run(true, 924, true);
                std::println!(
                    "normal_control={normal_control:?} normal_short={normal_short:?} wide_control={wide_control:?} wide_short={wide_short:?}"
                );
                assert_ne!(normal_control, Some(0x1000));
                assert_eq!(normal_short, None);
                assert_ne!(wide_control, Some(crate::MAP_32BIT_BEGIN));
                assert_eq!(wide_short, None);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn remap_file_pages_read_failure_preserves_records() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(short: bool, seed: u64, capacity:u32) -> Result<(), i32> {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: capacity };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::vm_flags_from(crate::PROT_READ, crate::MAP_SHARED);
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: flags,
                        vm_pgoff: 0,
                        vm_file: 1,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x2000,
                        vm_end: 0x3000,
                        vm_flags: flags,
                        vm_pgoff: 1,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    let base = mm.pool.base_pfn;
                    let base_addr = base << 12;
                    let mut addresses = [mm.slots[0].unwrap(), mm.slots[1].unwrap(),u64::MAX];
                    if capacity==3 {
                        addresses[2]=mm.alloc_record(&a).unwrap();
                    }
                    addresses.sort();
                    if capacity==3 {
                        mm.pool.free(mm.model,addresses[2]).unwrap();
                    }
                    let (low, high) = (addresses[0], addresses[1]);
                    assert_eq!(low, base_addr);
                    assert_eq!(high, base_addr + 64);
                    mm.slots[0] = Some(low);
                    mm.slots[1] = Some(high);
                    mm.write_record(low, &a).unwrap();
                    mm.write_record(high, &b).unwrap();
                    let original_window = if short {
                        let bytes = mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec();
                        let short_bytes = Box::leak(vec![0u8; 64].into_boxed_slice());
                        short_bytes.copy_from_slice(&bytes);
                        let short = buddy::PageData::new(base, short_bytes);
                        Some(core::mem::replace(&mut mm.model.page_data, short))
                    } else {
                        None
                    };
                    let result = crate::remap_file_pages(
                        &mut mm,
                        0x1000,
                        0x2000,
                        0,
                        0,
                        0,
                        crate::DEFAULT_MAX_MAP_COUNT,
                    );
                    let a_after = mm.get(0);
                    let b_after = mm.get(1);
                    if let Some(window) = original_window {
                        mm.model.page_data = window;
                    }
                    std::println!(
                        "short={short} result={result:?} a_after={a_after:?} final_a={:?} final_b={:?}",
                        mm.get(0),
                        mm.get(1)
                    );
                    if short {
                        assert_eq!(result, Err(-12));
                        assert!(b_after.is_none());
                        assert_eq!(a_after, Some(a));
                        assert_eq!(mm.get(0), Some(a));
                        assert_eq!(mm.get(1), Some(b));
                        assert_eq!(mm.map_count(), 2);
                    } else if capacity==2 {
                        assert_eq!(result, Err(-12));
                        assert_eq!(mm.map_count(),0);
                        assert_eq!(mm.pool.inuse,0);
                    } else {
                        assert!(result.is_ok());
                        assert_eq!(mm.map_count(), 1);
                        assert_eq!(mm.get(0).unwrap().vm_end, 0x3000);
                    }
                    result
                }
                let control = run(false, 927,3);
                assert_eq!(run(false,927,2),Err(-12));
                let short = run(true, 928,2);
                std::println!("control={control:?} short={short:?}");
                assert!(control.is_ok());
                assert_eq!(short, Err(-12));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn madvise_merge_remove_failure_restores_records() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(fail_free: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: crate::VM_READ,
                        vm_pgoff: 0,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x2000,
                        vm_end: 0x3000,
                        vm_flags: crate::VM_READ,
                        vm_pgoff: 1,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    if fail_free {
                        mm.pool.inuse = 0;
                    }
                    let advised_a = VmArea {
                        vm_flags: a.vm_flags | crate::VM_DONTCOPY,
                        ..a
                    };
                    let advised_b = VmArea {
                        vm_flags: b.vm_flags | crate::VM_DONTCOPY,
                        ..b
                    };
                    let result = crate::do_madvise(&mut mm, 0x1000, 0x2000, crate::MADV_DONTFORK);
                    std::println!(
                        "fail_free={fail_free} result={result:?} final_a={:?} final_b={:?}",
                        mm.get(0),
                        mm.get(1)
                    );
                    if fail_free {
                        assert_eq!(result, Err(-12));
                        assert_eq!(mm.get(0), Some(advised_a));
                        assert_eq!(mm.get(1), Some(advised_b));
                        assert_eq!(mm.map_count(), 2);
                    } else {
                        assert_eq!(result, Ok(()));
                        assert_eq!(mm.map_count(), 1);
                        assert_eq!(mm.get(0).unwrap().vm_end, 0x3000);
                    }
                }
                run(false, 931);
                run(true, 932);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn mmap_merge_remove_failure_restores_records() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(fail_free: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: crate::VM_READ,
                        vm_pgoff: 0,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x3000,
                        vm_end: 0x4000,
                        vm_flags: crate::VM_READ,
                        vm_pgoff: 2,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    if fail_free {
                        mm.pool.inuse = 0;
                    }
                    let result = crate::mmap_region(&mut mm, 0x2000, 0x3000, crate::VM_READ, 1, 0);
                    std::println!(
                        "fail_free={fail_free} result={result:?} final_a={:?} final_b={:?}",
                        mm.get(0),
                        mm.get(1)
                    );
                    if fail_free {
                        assert_eq!(result, Err(-12));
                        assert_eq!(mm.get(0), Some(a));
                        assert_eq!(mm.get(1), Some(b));
                        assert_eq!(mm.map_count(), 2);
                    } else {
                        assert_eq!(result, Ok(0x2000));
                        assert_eq!(mm.map_count(), 1);
                        assert_eq!(mm.get(0).unwrap().vm_end, 0x4000);
                    }
                }
                run(false, 933);
                run(true, 934);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn brk_overlap_rejected_without_mutation() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(overlap: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::VM_READ | crate::VM_WRITE | crate::VM_MAYREAD | crate::VM_MAYWRITE | crate::VM_MAYEXEC;
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: flags,
                        vm_pgoff: 1,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    mm.insert(a).unwrap();
                    let b = VmArea {
                        vm_start: 0x2500,
                        vm_end: 0x3500,
                        vm_flags: crate::VM_READ,
                        vm_pgoff: 1,
                        ..a
                    };
                    if overlap {
                        mm.insert(b).unwrap();
                    }
                    mm.brk = 0x2000;
                    mm.start_brk = 0x1000;
                    let result = crate::do_brk(&mut mm, 0x3000, crate::DEFAULT_MAX_MAP_COUNT);
                    let brk_after = mm.brk;
                    std::println!(
                        "overlap={overlap} result={result:#x} brk_after={brk_after:#x} final_a={:?} final_b={:?}",
                        mm.get(0),
                        mm.get(1)
                    );
                    if overlap {
                        assert_eq!(result, 0x2000);
                        assert_eq!(brk_after, 0x2000);
                        assert_eq!(mm.get(0), Some(a));
                        assert_eq!(mm.get(1), Some(b));
                        assert_eq!(mm.map_count(), 2);
                    } else {
                        assert_eq!(result, 0x3000);
                        assert_eq!(brk_after, 0x3000);
                        assert_eq!(mm.get(0).unwrap().vm_end, 0x3000);
                        assert_eq!(mm.map_count(), 1);
                    }
                }
                run(false, 937);
                run(true, 938);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn mprotect_early_errors_preserve_records() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(scenario: u8, fail_free: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 3 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::VM_READ | crate::VM_MAYREAD;
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: flags,
                        vm_pgoff: 0,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x2000,
                        vm_end: 0x3000,
                        vm_pgoff: 1,
                        ..a
                    };
                    let c = VmArea {
                        vm_start: 0x4000,
                        vm_end: 0x5000,
                        vm_pgoff: 3,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    if scenario == 1 {
                        mm.insert(c).unwrap();
                    }
                    if fail_free {
                        mm.pool.inuse = 0;
                    }
                    let (len, prot, expected_error, expected_count) = match scenario {
                        0 => (0x3000, crate::PROT_READ, -12, 2),
                        1 => (0x3000, crate::PROT_READ, -12, 3),
                        2 => (0x1000, crate::PROT_WRITE, -13, 2),
                        _ => unreachable!(),
                    };
                    let result = crate::do_mprotect(&mut mm, 0x1000, len, prot, false);
                    std::println!(
                        "scenario={scenario} fail_free={fail_free} result={result:?} final_a={:?} final_b={:?} final_c={:?}",
                        mm.get(0),
                        mm.get(1),
                        mm.get(2)
                    );
                    assert_eq!(result, Err(expected_error));
                    assert_eq!(mm.get(0), Some(a));
                    assert_eq!(mm.get(1), Some(b));
                    assert_eq!(mm.get(2), if scenario == 1 { Some(c) } else { None });
                    assert_eq!(mm.map_count(), expected_count);
                }
                for scenario in 0..3 {
                    run(scenario, false, 941 + scenario as u64 * 2);
                    run(scenario, true, 942 + scenario as u64 * 2);
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn mprotect_two_releases_validate_before_first_free() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let mut model = seeded_model();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 947)
                    .unwrap();
                let mut cache = cache();
                cache.oo = KmemCacheOrderObjects { x: 3 };
                cache.min = cache.oo;
                let mut mm = SlabMmStruct::new(
                    &mut model,
                    &[ZONE_DMA],
                    0,
                    &cache,
                    0,
                    gfp::GFP_ALLOWED_MASK_BOOT,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .unwrap();
                let left = VmArea {
                    vm_end: 0x2000,
                    vm_flags: crate::VM_READ | crate::VM_MAYREAD | crate::VM_MAYWRITE,
                    ..vma()
                };
                let middle = VmArea {
                    vm_start: 0x2000,
                    vm_end: 0x3000,
                    vm_flags: crate::VM_WRITE | crate::VM_MAYREAD | crate::VM_MAYWRITE,
                    vm_pgoff: 1,
                    ..left
                };
                let right = VmArea {
                    vm_start: 0x3000,
                    vm_end: 0x4000,
                    vm_flags: left.vm_flags | crate::VM_SOFTDIRTY,
                    vm_pgoff: 2,
                    ..left
                };
                for v in [left, middle, right] {
                    mm.insert(v).unwrap();
                }
                let slots = mm.slots;
                let inuse = mm.pool.inuse;
                assert_eq!(inuse, 3);
                mm.pool.inuse = 1;
                assert_eq!(
                    crate::do_mprotect(&mut mm, 0x2000, 0x1000, crate::PROT_READ, false),
                    Err(-12)
                );
                assert_eq!(mm.map_count(), 3);
                assert_eq!(mm.slots, slots);
                assert_eq!(mm.pool.inuse, 1);
                for (i, v) in [left, middle, right].into_iter().enumerate() {
                    assert_eq!(mm.get(i), Some(v));
                    assert!(!mm.pool.is_free(mm.model, slots[i].unwrap()).unwrap());
                }

                mm.pool.inuse = inuse;
                crate::do_mprotect(&mut mm, 0x2000, 0x1000, crate::PROT_READ, false).unwrap();
                assert_eq!(mm.map_count(), 1);
                assert_eq!(mm.pool.inuse, 1);
                assert_eq!(mm.slots[0], slots[0]);
                assert_eq!(
                    mm.get(0),
                    Some(VmArea {
                        vm_end: right.vm_end,
                        vm_flags: right.vm_flags,
                        ..left
                    })
                );
                for addr in slots[1..3].iter().flatten() {
                    assert!(mm.pool.is_free(mm.model, *addr).unwrap());
                }
                crate::do_munmap(&mut mm, 0x1000, 0x3000).unwrap();
                assert_eq!(mm.pool.inuse, 0);
                mm.insert(left).unwrap();
                assert_eq!(mm.slots[0], slots[0]);
                assert_eq!(mm.get(0), Some(left));

                // Reuse the released objects for a lock transition. A failed
                // merge must leave the original charge and both owners intact.
                let locked = VmArea {
                    vm_flags: left.vm_flags | crate::VM_LOCKED,
                    ..middle
                };
                mm.insert(locked).unwrap();
                mm.locked_vm = 1;
                let owners = mm.slots;
                mm.pool.inuse = 0;
                assert_eq!(
                    crate::do_mlock(&mut mm, 0x1000, 0x1000, true, 2, false, true),
                    Err(-12)
                );
                assert_eq!(mm.locked_vm, 1);
                assert_eq!(mm.slots, owners);
                assert_eq!(mm.get(0), Some(left));
                assert_eq!(mm.get(1), Some(locked));
                mm.pool.inuse = 2;
                crate::do_mlock(&mut mm, 0x1000, 0x1000, true, 2, false, true).unwrap();
                assert_eq!(mm.locked_vm, 2);
                assert_eq!(mm.map_count(), 1);
                assert_eq!(mm.slots[0], owners[1]);
                assert_eq!(mm.get(0).unwrap().vm_flags, locked.vm_flags);
                crate::do_munmap(&mut mm, 0x1000, 0x2000).unwrap();
                assert_eq!(mm.locked_vm, 0);
                assert_eq!(mm.pool.inuse, 0);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn mprotect_partial_merge_checked_recovery() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(fail_free: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 3 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: crate::VM_READ | crate::VM_MAYREAD | crate::VM_MAYWRITE,
                        vm_pgoff: 0,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x2000,
                        vm_end: 0x3000,
                        vm_flags: crate::VM_WRITE | crate::VM_MAYREAD | crate::VM_MAYWRITE,
                        vm_pgoff: 1,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    let slots = mm.slots;
                    if fail_free {
                        mm.pool.inuse = 0;
                    }
                    let result =
                        crate::do_mprotect(&mut mm, 0x1000, 0x3000, crate::PROT_WRITE, false);
                    let changed_a = VmArea {
                        vm_flags: b.vm_flags,
                        ..a
                    };
                    std::println!(
                        "partial fail_free={fail_free} result={result:?} final_a={:?} final_b={:?}",
                        mm.get(0),
                        mm.get(1)
                    );
                    assert_eq!(result, Err(-12));
                    if fail_free {
                        // The earlier flag update remains, but the failed merge
                        // must not leave the left record extended over B.
                        assert_eq!(mm.get(0), Some(changed_a));
                        assert_eq!(mm.get(1), Some(b));
                        assert_eq!(mm.map_count(), 2);
                        assert_eq!(mm.slots, slots);
                    } else {
                        let merged = VmArea {
                            vm_end: b.vm_end,
                            ..changed_a
                        };
                        assert_eq!(mm.get(0), Some(merged));
                        assert_eq!(mm.get(1), None);
                        assert_eq!(mm.map_count(), 1);
                        // A right-only merge keeps B. A subsequent start
                        // split allocates below and keeps B on the right.
                        assert_eq!(mm.slots[0], slots[1]);
                        assert_eq!(mm.pool.inuse, 1);
                        crate::do_mprotect(&mut mm, 0x2000, 0x1000, crate::PROT_READ, false)
                            .unwrap();
                        assert_eq!(mm.slots[1], slots[1]);
                        assert_eq!(mm.get(0), Some(changed_a));
                        assert_eq!(mm.get(1).unwrap().vm_pgoff, 1);
                        assert_eq!(mm.pool.inuse, 2);
                        let lower = mm.slots[0];
                        crate::do_mprotect(&mut mm, 0x2000, 0x1000, crate::PROT_WRITE, false)
                            .unwrap();
                        assert_eq!(mm.slots[0], lower);
                        assert_eq!(mm.get(0), Some(merged));
                        assert_eq!(mm.pool.inuse, 1);
                        crate::do_munmap(&mut mm, 0x1000, 0x2000).unwrap();
                        assert_eq!(mm.pool.inuse, 0);
                        assert_eq!(mm.map_count(), 0);
                    }
                }
                run(false, 945);
                run(true, 946);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn brk_extension_requires_matching_attributes() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(compatible: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let data_flags = crate::VM_READ
                        | crate::VM_WRITE
                        | crate::VM_MAYREAD
                        | crate::VM_MAYWRITE
                        | crate::VM_MAYEXEC;
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: if compatible {
                            data_flags
                        } else {
                            crate::VM_READ | crate::VM_MAYREAD
                        },
                        vm_pgoff: 1,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    mm.insert(a).unwrap();
                    mm.brk = 0x2000;
                    mm.start_brk = 0x1000;
                    let result = crate::do_brk(&mut mm, 0x3000, crate::DEFAULT_MAX_MAP_COUNT);
                    std::println!(
                        "compatible={compatible} result={result:#x} brk={:#x} final_a={:?} final_b={:?}",
                        mm.brk,
                        mm.get(0),
                        mm.get(1)
                    );
                    assert_eq!(result, 0x3000);
                    assert_eq!(mm.brk, 0x3000);
                    if compatible {
                        assert_eq!(mm.map_count(), 1);
                        assert_eq!(mm.get(0).unwrap().vm_end, 0x3000);
                        assert_eq!(mm.get(0).unwrap().vm_flags, data_flags);
                        assert!(mm.get(1).is_none());
                    } else {
                        assert_eq!(mm.get(0), Some(a));
                        let b = mm.get(1).unwrap();
                        assert_eq!(b.vm_start, 0x2000);
                        assert_eq!(b.vm_end, 0x3000);
                        assert_eq!(b.vm_flags, data_flags);
                        assert_eq!(b.vm_pgoff, 2);
                        assert_eq!(mm.map_count(), 2);
                    }
                }
                run(true, 950);
                run(false, 951);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn brk_expansion_does_not_global_merge() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(fail_free: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::VM_READ
                        | crate::VM_WRITE
                        | crate::VM_MAYREAD
                        | crate::VM_MAYWRITE
                        | crate::VM_MAYEXEC;
                    let p = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: flags,
                        vm_pgoff: 1,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let a = VmArea {
                        vm_start: 0x2000,
                        vm_end: 0x3000,
                        vm_pgoff: 2,
                        ..p
                    };
                    mm.insert(p).unwrap();
                    mm.insert(a).unwrap();
                    if fail_free {
                        mm.pool.inuse = 0;
                    }
                    mm.brk = 0x3000;
                    mm.start_brk = 0x2000;
                    let result = crate::do_brk(&mut mm, 0x4000, crate::DEFAULT_MAX_MAP_COUNT);
                    std::println!(
                        "global_merge fail_free={fail_free} result={result:#x} brk={:#x} final_p={:?} final_a={:?}",
                        mm.brk,
                        mm.get(0),
                        mm.get(1)
                    );
                    assert_eq!(result, 0x4000);
                    assert_eq!(mm.brk, 0x4000);
                    assert_eq!(mm.get(0), Some(p));
                    let extended = VmArea {
                        vm_end: 0x4000,
                        ..a
                    };
                    assert_eq!(mm.get(1), Some(extended));
                    assert_eq!(mm.map_count(), 2);
                }
                run(false, 952);
                run(true, 953);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn sticky_merge_preserves_softdirty() {
        let flags = crate::VM_READ
            | crate::VM_WRITE
            | crate::VM_MAYREAD
            | crate::VM_MAYWRITE
            | crate::VM_MAYEXEC;
        for scenario in 0..3 {
            let mut mm = crate::MmStruct::default();
            let a = VmArea {
                vm_start: 0x1000,
                vm_end: 0x2000,
                vm_flags: flags | crate::VM_SOFTDIRTY,
                vm_pgoff: 1,
                vm_file: 0,
                allocated: true,
                unfaulted_anon: false,
            };
            let b = VmArea {
                vm_start: 0x3000,
                vm_end: 0x4000,
                vm_flags: flags,
                vm_pgoff: 3,
                ..a
            };
            let (expected_start, expected_end, expected_pgoff) = match scenario {
                0 => {
                    mm.vmas[0] = Some(a);
                    mm.vmas[1] = Some(b);
                    mm.map_count = 2;
                    (0x1000, 0x4000, 1)
                }
                1 => {
                    mm.vmas[0] = Some(VmArea {
                        vm_flags: flags | crate::VM_SOFTDIRTY,
                        ..b
                    });
                    mm.map_count = 1;
                    (0x2000, 0x4000, 2)
                }
                2 => {
                    mm.vmas[0] = Some(a);
                    mm.map_count = 1;
                    (0x1000, 0x3000, 1)
                }
                _ => unreachable!(),
            };
            let result = crate::mmap_region(&mut mm, 0x2000, 0x3000, flags, 2, 0);
            std::println!(
                "sticky scenario={scenario} result={result:?} map_count={} final_a={:?} final_b={:?}",
                mm.map_count,
                mm.vmas[0],
                mm.vmas[1]
            );
            assert_eq!(result, Ok(0x2000));
            assert_eq!(mm.map_count, 1);
            let merged = mm.vmas[0].unwrap();
            assert_eq!(merged.vm_start, expected_start);
            assert_eq!(merged.vm_end, expected_end);
            assert_eq!(merged.vm_pgoff, expected_pgoff);
            assert_eq!(merged.vm_flags, flags | crate::VM_SOFTDIRTY);
            assert!(mm.vmas[1].is_none());
        }
    }

    #[test]
    fn sticky_slab_merge_preserves_softdirty_and_rolls_back() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(fail_free: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::VM_READ
                        | crate::VM_WRITE
                        | crate::VM_MAYREAD
                        | crate::VM_MAYWRITE
                        | crate::VM_MAYEXEC;
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: flags | crate::VM_SOFTDIRTY,
                        vm_pgoff: 1,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x3000,
                        vm_end: 0x4000,
                        vm_flags: flags,
                        vm_pgoff: 3,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    if fail_free {
                        mm.pool.inuse = 0;
                    }
                    let result = crate::mmap_region(&mut mm, 0x2000, 0x3000, flags, 2, 0);
                    std::println!(
                        "sticky_slab fail_free={fail_free} result={result:?} map_count={} final_a={:?} final_b={:?}",
                        mm.map_count(),
                        mm.get(0),
                        mm.get(1)
                    );
                    if fail_free {
                        assert_eq!(result, Err(-12));
                        assert_eq!(mm.get(0), Some(a));
                        assert_eq!(mm.get(1), Some(b));
                        assert_eq!(mm.map_count(), 2);
                    } else {
                        assert_eq!(result, Ok(0x2000));
                        assert_eq!(mm.map_count(), 1);
                        let merged = mm.get(0).unwrap();
                        assert_eq!(merged.vm_start, 0x1000);
                        assert_eq!(merged.vm_end, 0x4000);
                        assert_eq!(merged.vm_pgoff, 1);
                        assert_eq!(merged.vm_flags, flags | crate::VM_SOFTDIRTY);
                        assert!(mm.get(1).is_none());
                    }
                }
                run(false, 955);
                run(true, 956);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn sticky_madvise_merge_preserves_softdirty() {
        let flags = crate::VM_READ
            | crate::VM_WRITE
            | crate::VM_MAYREAD
            | crate::VM_MAYWRITE
            | crate::VM_MAYEXEC;
        let a = VmArea {
            vm_start: 0x1000,
            vm_end: 0x2000,
            vm_flags: flags | crate::VM_SOFTDIRTY,
            vm_pgoff: 1,
            vm_file: 0,
            allocated: true,
            unfaulted_anon: false,
        };
        let b = VmArea {
            vm_start: 0x2000,
            vm_end: 0x3000,
            vm_flags: flags,
            vm_pgoff: 2,
            ..a
        };
        let mut mm = crate::MmStruct::default();
        mm.vmas[0] = Some(a);
        mm.vmas[1] = Some(b);
        mm.map_count = 2;
        let result = crate::do_madvise(&mut mm, 0x1000, 0x2000, crate::MADV_DONTFORK);
        std::println!(
            "sticky_madvise result={result:?} map_count={} final_a={:?} final_b={:?}",
            mm.map_count,
            mm.vmas[0],
            mm.vmas[1]
        );
        assert_eq!(result, Ok(()));
        assert_eq!(mm.map_count, 1);
        let merged = mm.vmas[0].unwrap();
        assert_eq!(merged.vm_start, 0x1000);
        assert_eq!(merged.vm_end, 0x3000);
        assert_eq!(merged.vm_pgoff, 1);
        assert_eq!(
            merged.vm_flags,
            flags | crate::VM_DONTCOPY | crate::VM_SOFTDIRTY
        );
        assert!(mm.vmas[1].is_none());
    }

    #[test]
    fn sticky_slab_madvise_merge_rolls_back() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(fail_free: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let flags = crate::VM_READ
                        | crate::VM_WRITE
                        | crate::VM_MAYREAD
                        | crate::VM_MAYWRITE
                        | crate::VM_MAYEXEC;
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: flags | crate::VM_SOFTDIRTY,
                        vm_pgoff: 1,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x2000,
                        vm_end: 0x3000,
                        vm_flags: flags,
                        vm_pgoff: 2,
                        ..a
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    if fail_free {
                        mm.pool.inuse = 0;
                    }
                    let result = crate::do_madvise(
                        &mut mm,
                        0x1000,
                        0x2000,
                        crate::MADV_DONTFORK,
                    );
                    let advised_a = VmArea {
                        vm_flags: a.vm_flags | crate::VM_DONTCOPY,
                        ..a
                    };
                    let advised_b = VmArea {
                        vm_flags: b.vm_flags | crate::VM_DONTCOPY,
                        ..b
                    };
                    std::println!(
                        "sticky_slab_madvise fail_free={fail_free} result={result:?} map_count={} final_a={:?} final_b={:?}",
                        mm.map_count(),
                        mm.get(0),
                        mm.get(1)
                    );
                    if fail_free {
                        assert_eq!(result, Err(-12));
                        assert_eq!(mm.get(0), Some(advised_a));
                        assert_eq!(mm.get(1), Some(advised_b));
                        assert_eq!(mm.map_count(), 2);
                    } else {
                        assert_eq!(result, Ok(()));
                        assert_eq!(mm.map_count(), 1);
                        let merged = mm.get(0).unwrap();
                        assert_eq!(merged.vm_start, 0x1000);
                        assert_eq!(merged.vm_end, 0x3000);
                        assert_eq!(merged.vm_pgoff, 1);
                        assert_eq!(
                            merged.vm_flags,
                            flags | crate::VM_DONTCOPY | crate::VM_SOFTDIRTY
                        );
                        assert!(mm.get(1).is_none());
                    }
                }
                run(false, 957);
                run(true, 958);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn replace_all_preflight_failures_preserve_original() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(mode: u8, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 2 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let original = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x5000,
                        vm_flags: crate::VM_READ,
                        vm_pgoff: 0,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    mm.insert(original).unwrap();
                    let replacements = [
                        VmArea {
                            vm_end: 0x3000,
                            ..original
                        },
                        VmArea {
                            vm_start: 0x3000,
                            vm_pgoff: 2,
                            ..original
                        },
                    ];
                    let mut original_window = None;
                    if mode == 0 {
                        mm.pool.inuse = 0;
                    } else {
                        let base = mm.pool.base_pfn;
                        let base_addr = base << 12;
                        let bytes = mm.model.page_data.bytes(base_addr, 64).unwrap().to_vec();
                        let short_bytes = Box::leak(vec![0u8; 32].into_boxed_slice());
                        short_bytes.copy_from_slice(&bytes[..32]);
                        let short = buddy::PageData::new(base, short_bytes);
                        original_window = Some(core::mem::replace(&mut mm.model.page_data, short));
                    }
                    let result = mm.replace_all(&replacements);
                    if let Some(window) = original_window {
                        mm.model.page_data = window;
                    }
                    std::println!(
                        "replace_preflight mode={mode} result={result:?} map_count={} final_a={:?}",
                        mm.map_count(),
                        mm.get(0)
                    );
                    assert_eq!(result, Err(-12));
                    assert_eq!(mm.get(0), Some(original));
                    assert_eq!(mm.map_count(), 1);
                }
                run(0, 959);
                run(1, 960);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn mprotect_unrelated_merge_preserves_outside_records() {
        let mut mm = crate::MmStruct::default();
        let a = VmArea {
            vm_start: 0x1000,
            vm_end: 0x2000,
            vm_flags: crate::VM_READ | crate::VM_MAYREAD | crate::VM_MAYWRITE,
            vm_pgoff: 1,
            vm_file: 0,
            allocated: true,
            unfaulted_anon: false,
        };
        let b = VmArea {
            vm_start: 0x2000,
            vm_end: 0x3000,
            vm_flags: crate::VM_WRITE | crate::VM_MAYREAD | crate::VM_MAYWRITE,
            vm_pgoff: 3,
            ..a
        };
        let c = VmArea {
            vm_start: 0x4000,
            vm_end: 0x5000,
            vm_flags: crate::VM_READ | crate::VM_MAYREAD,
            vm_pgoff: 4,
            ..a
        };
        let d = VmArea {
            vm_start: 0x5000,
            vm_end: 0x6000,
            vm_pgoff: 5,
            ..c
        };
        mm.vmas[0] = Some(a);
        mm.vmas[1] = Some(b);
        mm.vmas[2] = Some(c);
        mm.vmas[3] = Some(d);
        mm.map_count = 4;
        let result = crate::do_mprotect(&mut mm, 0x1000, 0x3000, crate::PROT_WRITE, false);
        std::println!(
            "scope result={result:?} map_count={} final_a={:?} final_b={:?} final_c={:?} final_d={:?}",
            mm.map_count,
            mm.vmas[0],
            mm.vmas[1],
            mm.vmas[2],
            mm.vmas[3]
        );
        assert_eq!(result, Err(-12));
        assert_eq!(mm.map_count, 4);
        assert_eq!(
            mm.vmas[0].unwrap().vm_flags,
            crate::VM_WRITE | crate::VM_MAYREAD | crate::VM_MAYWRITE
        );
        assert_eq!(mm.vmas[1], Some(b));
        assert_eq!(mm.vmas[2], Some(c));
        assert_eq!(mm.vmas[3], Some(d));
    }

    #[test]
    fn mprotect_scoped_merge_rolls_back() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(fail_free: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 4 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: crate::VM_READ | crate::VM_MAYREAD | crate::VM_MAYWRITE,
                        vm_pgoff: 1,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let b = VmArea {
                        vm_start: 0x2000,
                        vm_end: 0x3000,
                        vm_flags: crate::VM_WRITE | crate::VM_MAYREAD | crate::VM_MAYWRITE,
                        vm_pgoff: 2,
                        ..a
                    };
                    let c = VmArea {
                        vm_start: 0x4000,
                        vm_end: 0x5000,
                        vm_flags: crate::VM_READ | crate::VM_MAYREAD,
                        vm_pgoff: 4,
                        ..a
                    };
                    let d = VmArea {
                        vm_start: 0x5000,
                        vm_end: 0x6000,
                        vm_pgoff: 5,
                        ..c
                    };
                    mm.insert(a).unwrap();
                    mm.insert(b).unwrap();
                    mm.insert(c).unwrap();
                    mm.insert(d).unwrap();
                    if fail_free {
                        mm.pool.inuse = 0;
                    }
                    let result = crate::do_mprotect(
                        &mut mm,
                        0x1000,
                        0x3000,
                        crate::PROT_WRITE,
                        false,
                    );
                    let changed_a = VmArea {
                        vm_flags: b.vm_flags,
                        ..a
                    };
                    std::println!(
                        "scope_slab fail_free={fail_free} result={result:?} map_count={} final_a={:?} final_b={:?} final_c={:?} final_d={:?}",
                        mm.map_count(),
                        mm.get(0),
                        mm.get(1),
                        mm.get(2),
                        mm.get(3)
                    );
                    assert_eq!(result, Err(-12));
                    if fail_free {
                        assert_eq!(mm.get(0), Some(changed_a));
                        assert_eq!(mm.get(1), Some(b));
                        assert_eq!(mm.get(2), Some(c));
                        assert_eq!(mm.get(3), Some(d));
                        assert_eq!(mm.map_count(), 4);
                    } else {
                        let merged = VmArea {
                            vm_end: b.vm_end,
                            ..changed_a
                        };
                        assert_eq!(mm.get(0), Some(merged));
                        assert_eq!(mm.get(1), Some(c));
                        assert_eq!(mm.get(2), Some(d));
                        assert!(mm.get(3).is_none());
                        assert_eq!(mm.map_count(), 3);
                    }
                }
                run(false, 963);
                run(true, 964);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn madvise_mlock_scope_preserves_outside_records() {
        let a = VmArea {
            vm_start: 0x1000,
            vm_end: 0x2000,
            vm_flags: crate::VM_READ | crate::VM_MAYREAD,
            vm_pgoff: 1,
            vm_file: 0,
            allocated: true,
            unfaulted_anon: false,
        };
        let c = VmArea {
            vm_start: 0x4000,
            vm_end: 0x5000,
            vm_flags: crate::VM_READ | crate::VM_MAYREAD,
            vm_pgoff: 4,
            ..a
        };
        let d = VmArea {
            vm_start: 0x5000,
            vm_end: 0x6000,
            vm_pgoff: 5,
            ..c
        };
        let mut madv = crate::MmStruct::default();
        madv.vmas[0] = Some(a);
        madv.vmas[1] = Some(c);
        madv.vmas[2] = Some(d);
        madv.map_count = 3;
        let madv_result = crate::do_madvise(&mut madv, 0x1000, 0x1000, crate::MADV_DONTFORK);
        std::println!(
            "madvise_scope result={madv_result:?} map_count={} final_a={:?} final_c={:?} final_d={:?}",
            madv.map_count,
            madv.vmas[0],
            madv.vmas[1],
            madv.vmas[2]
        );
        assert_eq!(madv_result, Ok(()));
        assert_eq!(madv.map_count, 3);
        assert_eq!(
            madv.vmas[0].unwrap().vm_flags & crate::VM_DONTCOPY,
            crate::VM_DONTCOPY
        );
        assert_eq!(madv.vmas[1], Some(c));
        assert_eq!(madv.vmas[2], Some(d));

        let mut lock = crate::MmStruct::default();
        lock.vmas[0] = Some(a);
        lock.vmas[1] = Some(c);
        lock.vmas[2] = Some(d);
        lock.map_count = 3;
        let lock_result = crate::do_mlock(&mut lock, 0x1000, 0x1000, true, u64::MAX, true, true);
        std::println!(
            "mlock_scope result={lock_result:?} map_count={} final_a={:?} final_c={:?} final_d={:?}",
            lock.map_count,
            lock.vmas[0],
            lock.vmas[1],
            lock.vmas[2]
        );
        assert_eq!(lock_result, Ok(()));
        assert_eq!(lock.map_count, 3);
        assert_eq!(
            lock.vmas[0].unwrap().vm_flags & crate::VM_LOCKED,
            crate::VM_LOCKED
        );
        assert_eq!(lock.vmas[1], Some(c));
        assert_eq!(lock.vmas[2], Some(d));
    }

    #[test]
    fn slab_sibling_scope_preserves_outside_records() {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                fn run(operation: u8, fail_free: bool, seed: u64) {
                    let mut model = seeded_model();
                    model
                        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
                        .unwrap();
                    let mut cache = cache();
                    cache.oo = KmemCacheOrderObjects { x: 3 };
                    cache.min = cache.oo;
                    let mut mm = SlabMmStruct::new(
                        &mut model,
                        &[ZONE_DMA],
                        0,
                        &cache,
                        0,
                        gfp::GFP_ALLOWED_MASK_BOOT,
                        SLAB_ALLOC_DEFAULT,
                        NUMA_NO_NODE,
                    )
                    .unwrap();
                    let a = VmArea {
                        vm_start: 0x1000,
                        vm_end: 0x2000,
                        vm_flags: crate::VM_READ | crate::VM_MAYREAD,
                        vm_pgoff: 1,
                        vm_file: 0,
                        allocated: true,
                        unfaulted_anon: false,
                    };
                    let c = VmArea {
                        vm_start: 0x4000,
                        vm_end: 0x5000,
                        vm_flags: crate::VM_READ | crate::VM_MAYREAD,
                        vm_pgoff: 4,
                        ..a
                    };
                    let d = VmArea {
                        vm_start: 0x5000,
                        vm_end: 0x6000,
                        vm_pgoff: 5,
                        ..c
                    };
                    mm.insert(a).unwrap();
                    mm.insert(c).unwrap();
                    mm.insert(d).unwrap();
                    if fail_free {
                        mm.pool.inuse = 0;
                    }
                    let result = match operation {
                        0 => crate::do_madvise(
                            &mut mm,
                            0x1000,
                            0x1000,
                            crate::MADV_DONTFORK,
                        ),
                        1 => crate::do_mlock(
                            &mut mm,
                            0x1000,
                            0x1000,
                            true,
                            u64::MAX,
                            true,
                            true,
                        ),
                        _ => unreachable!(),
                    };
                    let expected_a = VmArea {
                        vm_flags: if operation == 0 {
                            a.vm_flags | crate::VM_DONTCOPY
                        } else {
                            a.vm_flags | crate::VM_LOCKED
                        },
                        ..a
                    };
                    let expected_locked = if operation == 0 { 0 } else { 1 };
                    std::println!(
                        "slab_sibling operation={operation} fail_free={fail_free} result={result:?} map_count={} final_a={:?} final_c={:?} final_d={:?} locked_vm={}",
                        mm.map_count(),
                        mm.get(0),
                        mm.get(1),
                        mm.get(2),
                        mm.locked_vm()
                    );
                    assert_eq!(result, Ok(()));
                    assert_eq!(mm.map_count(), 3);
                    assert_eq!(mm.get(0), Some(expected_a));
                    assert_eq!(mm.get(1), Some(c));
                    assert_eq!(mm.get(2), Some(d));
                    assert_eq!(mm.locked_vm(), expected_locked);
                }
                for operation in 0..2 {
                    run(operation, false, 965 + operation as u64 * 2);
                    run(operation, true, 966 + operation as u64 * 2);
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    struct FailSetStore {
        inner: crate::MmStruct,
        fail_remove: bool,
        fail_set: usize,
        delegate_set: bool,
    }

    impl FailSetStore {
        fn new(inner: crate::MmStruct) -> Self {
            Self {
                inner,
                fail_remove: false,
                fail_set: 0,
                delegate_set: false,
            }
        }

        fn failing_remove(inner: crate::MmStruct) -> Self {
            Self {
                inner,
                fail_remove: true,
                fail_set: 0,
                delegate_set: false,
            }
        }

        fn failing_set(inner: crate::MmStruct, failures: usize) -> Self {
            Self {
                inner,
                fail_remove: false,
                fail_set: failures,
                delegate_set: true,
            }
        }
    }

    impl VmaStore for FailSetStore {
        fn map_count(&self) -> usize {
            self.inner.map_count
        }
        fn task_size(&self) -> u64 {
            self.inner.task_size
        }
        fn mmap_base(&self) -> u64 {
            self.inner.mmap_base
        }
        fn add_locked_vm(&mut self, delta: i64) {
            VmaStore::add_locked_vm(&mut self.inner, delta);
        }
        fn find_vma(&self, addr: u64) -> Option<VmArea> {
            VmaStore::find_vma(&self.inner, addr)
        }
        fn find_vma_intersection(&self, start: u64, end: u64) -> Option<usize> {
            VmaStore::find_vma_intersection(&self.inner, start, end)
        }
        fn for_each_vma(&self, f: &mut dyn FnMut(&VmArea)) {
            VmaStore::for_each_vma(&self.inner, f);
        }
        fn insert_mapping(&mut self, vma: VmArea, exclude: Option<u64>) -> Result<u64, i32> {
            self.inner.insert_mapping(vma, exclude)
        }
        fn replace_all(&mut self, vmas: &[VmArea]) -> Result<(), i32> {
            VmaStore::replace_all(&mut self.inner, vmas)
        }
        fn get(&self, idx: usize) -> Option<VmArea> {
            VmaStore::get(&self.inner, idx)
        }
        fn set(&mut self, idx: usize, vma: VmArea) -> bool {
            if self.fail_set != 0 {
                self.fail_set -= 1;
                return false;
            }
            if self.delegate_set {
                VmaStore::set(&mut self.inner, idx, vma)
            } else {
                false
            }
        }
        fn remove_at(&mut self, idx: usize) -> bool {
            if self.fail_remove {
                false
            } else {
                VmaStore::remove_at(&mut self.inner, idx)
            }
        }
        fn split_vma(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
            VmaStore::split_vma(&mut self.inner, idx, addr)
        }
        fn split_vma_below(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
            VmaStore::split_vma_below(&mut self.inner, idx, addr)
        }
        fn brk(&self) -> u64 {
            self.inner.brk
        }
        fn set_brk(&mut self, brk: u64) {
            self.inner.brk = brk;
        }
        fn start_brk(&self) -> u64 {
            self.inner.start_brk
        }
        fn locked_vm(&self) -> u64 {
            self.inner.locked_vm
        }
    }

    #[test]
    fn mremap_set_failure_preserves_original() {
        let mut inner = crate::MmStruct::default();
        let a = VmArea {
            vm_start: 0x1000,
            vm_end: 0x2000,
            vm_flags: crate::VM_READ | crate::VM_LOCKED,
            vm_pgoff: 1,
            vm_file: 0,
            allocated: true,
            unfaulted_anon: false,
        };
        inner.vmas[0] = Some(a);
        inner.map_count = 1;
        inner.locked_vm = 1;
        let mut store = FailSetStore::new(inner);
        let result = crate::do_mremap(&mut store, 0x1000, 0x1000, 0x2000, 0, 0);
        std::println!(
            "mremap_set result={result:?} final_a={:?} locked_vm={}",
            store.inner.vmas[0],
            store.inner.locked_vm
        );
        assert_eq!(result, Err(-12));
        assert_eq!(store.inner.vmas[0].unwrap().vm_end, 0x2000);
        assert_eq!(store.inner.locked_vm, 1);
    }

    #[test]
    fn dontunmap_set_failure_retry_preserves_ownership() {
        let source = VmArea {
            vm_start: 0x1000,
            vm_end: 0x2000,
            vm_flags: crate::VM_READ | crate::VM_LOCKED,
            vm_pgoff: 1,
            ..vma()
        };
        let mut inner = crate::MmStruct::default();
        inner.vmas[0] = Some(source);
        inner.map_count = 1;
        inner.locked_vm = 1;
        let mut store = FailSetStore::failing_set(inner, 2);
        let flags = crate::MREMAP_FIXED | crate::MREMAP_MAYMOVE | crate::MREMAP_DONTUNMAP;
        let first = crate::do_mremap(
            &mut store,
            0x1000,
            crate::PAGE_SIZE,
            crate::PAGE_SIZE,
            flags,
            0x4000,
        );
        std::println!(
            "dontunmap first result={first:?} map_count={} source={:?} target={:?} locked_vm={}",
            store.inner.map_count,
            store.inner.vmas[0],
            store.inner.vmas[1],
            store.inner.locked_vm
        );
        assert_eq!(first, Err(-12));
        assert_eq!(store.inner.map_count, 2);
        assert_eq!(store.inner.locked_vm, 2);
        let source_after = store.inner.vmas[0];
        let target_after = store.inner.vmas[1];
        assert!(source_after.unwrap().vm_flags & crate::VM_LOCKED != 0);
        assert!(target_after.unwrap().vm_flags & crate::VM_LOCKED != 0);

        let second = crate::do_mremap(
            &mut store,
            0x1000,
            crate::PAGE_SIZE,
            crate::PAGE_SIZE,
            flags,
            0x4000,
        );
        std::println!(
            "dontunmap retry result={second:?} map_count={} source={:?} target={:?} locked_vm={}",
            store.inner.map_count,
            store.inner.vmas[0],
            store.inner.vmas[1],
            store.inner.locked_vm
        );
        assert_eq!(second, Err(-12));
        assert_eq!(store.inner.map_count, 2);
        assert_eq!(store.inner.locked_vm, 2);
        assert_eq!(store.inner.vmas[0], source_after);
        assert_eq!(store.inner.vmas[1], target_after);

        let third = crate::do_mremap(
            &mut store,
            0x1000,
            crate::PAGE_SIZE,
            crate::PAGE_SIZE,
            flags,
            0x4000,
        );
        std::println!(
            "dontunmap third result={third:?} map_count={} source={:?} target={:?} locked_vm={}",
            store.inner.map_count,
            store.inner.vmas[0],
            store.inner.vmas[1],
            store.inner.locked_vm
        );
        assert_eq!(third, Ok(0x4000));
        assert_eq!(store.inner.map_count, 2);
        assert_eq!(store.inner.locked_vm, 1);
        assert_eq!(store.inner.vmas[0].unwrap().vm_flags & crate::VM_LOCKED, 0);
        assert!(store.inner.vmas[1].unwrap().vm_flags & crate::VM_LOCKED != 0);

        assert_eq!(
            crate::do_munmap(&mut store, 0x4000, crate::PAGE_SIZE),
            Ok(())
        );
        assert_eq!(
            crate::do_munmap(&mut store, 0x1000, crate::PAGE_SIZE),
            Ok(())
        );
        std::println!(
            "dontunmap teardown map_count={} locked_vm={}",
            store.inner.map_count,
            store.inner.locked_vm
        );
        assert_eq!(store.inner.map_count, 0);
        assert_eq!(store.inner.locked_vm, 0);
    }

    #[test]
    fn dontunmap_cleanup_failure_retains_records_and_charges() {
        let source = VmArea {
            vm_start: 0x1000,
            vm_end: 0x2000,
            vm_flags: crate::VM_READ | crate::VM_LOCKED,
            vm_pgoff: 1,
            ..vma()
        };
        let mut inner = crate::MmStruct::default();
        inner.vmas[0] = Some(source);
        inner.map_count = 1;
        inner.locked_vm = 1;
        let mut store = FailSetStore::failing_set(inner, 1);
        store.fail_remove = true;
        let flags = crate::MREMAP_FIXED | crate::MREMAP_MAYMOVE | crate::MREMAP_DONTUNMAP;
        let first = crate::do_mremap(
            &mut store,
            0x1000,
            crate::PAGE_SIZE,
            crate::PAGE_SIZE,
            flags,
            0x4000,
        );
        assert_eq!(first, Err(-12));
        assert_eq!(store.inner.map_count, 2);
        assert_eq!(store.inner.locked_vm, 2);
        let source_after = store.inner.vmas[0];
        let target_after = store.inner.vmas[1];

        let second = crate::do_mremap(
            &mut store,
            0x1000,
            crate::PAGE_SIZE,
            crate::PAGE_SIZE,
            flags,
            0x4000,
        );
        std::println!(
            "dontunmap cleanup failure result={second:?} map_count={} source={:?} target={:?} locked_vm={}",
            store.inner.map_count,
            store.inner.vmas[0],
            store.inner.vmas[1],
            store.inner.locked_vm
        );
        assert_eq!(second, Err(-12));
        assert_eq!(store.inner.map_count, 2);
        assert_eq!(store.inner.locked_vm, 2);
        assert_eq!(store.inner.vmas[0], source_after);
        assert_eq!(store.inner.vmas[1], target_after);

        store.fail_remove = false;
        assert_eq!(
            crate::do_mremap(
                &mut store,
                0x1000,
                crate::PAGE_SIZE,
                crate::PAGE_SIZE,
                flags,
                0x4000,
            ),
            Ok(0x4000)
        );
        assert_eq!(store.inner.locked_vm, 1);
        store.fail_remove = true;
        assert_eq!(
            crate::do_munmap(&mut store, 0x4000, crate::PAGE_SIZE),
            Err(-12)
        );
        assert_eq!(store.inner.map_count, 2);
        assert_eq!(store.inner.locked_vm, 1);
        store.fail_remove = false;
        assert_eq!(
            crate::do_munmap(&mut store, 0x4000, crate::PAGE_SIZE),
            Ok(())
        );
        assert_eq!(
            crate::do_munmap(&mut store, 0x1000, crate::PAGE_SIZE),
            Ok(())
        );
        assert_eq!(store.inner.map_count, 0);
        assert_eq!(store.inner.locked_vm, 0);
    }

    #[test]
    fn mremap_fixed_destination_remove_failure_preserves_records() {
        let mut inner = crate::MmStruct::default();
        let source = VmArea {
            vm_start: 0x1000,
            vm_end: 0x2000,
            vm_flags: crate::VM_READ | crate::VM_MAYREAD,
            vm_pgoff: 1,
            vm_file: 0,
            allocated: true,
            unfaulted_anon: false,
        };
        let target = VmArea {
            vm_start: 0x4000,
            vm_end: 0x5000,
            vm_flags: crate::VM_WRITE | crate::VM_MAYWRITE,
            vm_pgoff: 2,
            vm_file: 0,
            allocated: true,
            unfaulted_anon: false,
        };
        inner.vmas[0] = Some(source);
        inner.vmas[1] = Some(target);
        inner.map_count = 2;
        let mut store = FailSetStore::failing_remove(inner);
        let result = crate::do_mremap(
            &mut store,
            0x1000,
            crate::PAGE_SIZE,
            crate::PAGE_SIZE,
            crate::MREMAP_FIXED | crate::MREMAP_MAYMOVE,
            0x4000,
        );
        std::println!(
            "mremap_fixed_destination_remove result={result:?} map_count={} source={:?} target={:?}",
            store.inner.map_count, store.inner.vmas[0], store.inner.vmas[1]
        );
        assert_eq!(result, Err(-12));
        assert_eq!(store.inner.map_count, 2);
        assert_eq!(store.inner.vmas[0], Some(source));
        assert_eq!(store.inner.vmas[1], Some(target));
    }

    #[test]
    fn mremap_fixed_shrink_failure_precedes_copy() {
        let mut inner = crate::MmStruct::default();
        let source = VmArea {
            vm_end: 0x2000,
            ..vma()
        };
        let tail = VmArea {
            vm_start: 0x2000,
            vm_end: 0x3000,
            vm_flags: crate::VM_WRITE,
            ..source
        };
        inner.vmas[0] = Some(source);
        inner.vmas[1] = Some(tail);
        inner.map_count = 2;
        let before = inner.vmas;
        let mut store = FailSetStore::failing_remove(inner);
        let flags = crate::MREMAP_FIXED | crate::MREMAP_MAYMOVE;
        assert_eq!(
            crate::do_mremap(&mut store, 0x1000, 0x2000, 0x1000, flags, 0x5000),
            Err(-12)
        );
        assert_eq!(store.inner.map_count, 2);
        assert_eq!(store.inner.vmas, before);
        store.fail_remove = false;
        assert_eq!(
            crate::do_mremap(&mut store, 0x1000, 0x2000, 0x1000, flags, 0x5000),
            Ok(0x5000)
        );
        assert_eq!(store.inner.map_count, 1);
        assert_eq!(store.inner.vmas[0].unwrap().vm_start, 0x5000);
    }

    #[test]
    fn mremap_source_cleanup_failure_can_retry_without_double_charge() {
        let mut source = vma();
        source.vm_flags |= crate::VM_LOCKED;
        let mut inner = crate::MmStruct::default();
        inner.vmas[0] = Some(source);
        inner.map_count = 1;
        inner.locked_vm = 4;
        let mut store = FailSetStore::failing_remove(inner);
        let flags = crate::MREMAP_FIXED | crate::MREMAP_MAYMOVE;
        let first = crate::do_mremap(
            &mut store,
            0x3000,
            crate::PAGE_SIZE,
            crate::PAGE_SIZE,
            flags,
            0x9000,
        );
        std::println!(
            "mremap_cleanup_first result={first:?} count={} locked={}",
            store.inner.map_count,
            store.inner.locked_vm
        );
        assert_eq!(first, Ok(0x9000));
        assert_eq!(store.inner.map_count, 4);
        assert_eq!(store.inner.locked_vm, 5);
        assert!(store.inner.find_vma_intersection(0x3000, 0x4000).is_some());

        store.fail_remove = false;
        let retry = crate::do_mremap(
            &mut store,
            0x3000,
            crate::PAGE_SIZE,
            crate::PAGE_SIZE,
            flags,
            0x9000,
        );
        std::println!(
            "mremap_cleanup_retry result={retry:?} count={} locked={}",
            store.inner.map_count,
            store.inner.locked_vm
        );
        assert_eq!(retry, Ok(0x9000));
        assert_eq!(store.inner.map_count, 3);
        assert_eq!(store.inner.locked_vm, 4);
        assert!(store.inner.find_vma_intersection(0x3000, 0x4000).is_none());
        assert_eq!(store.inner.find_vma(0x9000).unwrap().vm_pgoff, 2);
        do_munmap(&mut store, 0x1000, 0x9000).unwrap();
        assert_eq!(store.inner.map_count, 0);
        assert_eq!(store.inner.locked_vm, 0);
    }

    #[test]
    fn brk_failure_returns_original_unaligned() {
        let mut inner = crate::MmStruct::default();
        inner.vmas[0] = Some(VmArea {
            vm_start: 0x1000,
            vm_end: 0x2000,
            vm_flags: crate::VM_READ
                | crate::VM_WRITE
                | crate::VM_MAYREAD
                | crate::VM_MAYWRITE
                | crate::VM_MAYEXEC,
            vm_pgoff: 1,
            vm_file: 0,
            allocated: true,
            unfaulted_anon: false,
        });
        inner.map_count = 1;
        inner.brk = 0x1800;
        inner.start_brk = 0x1000;
        let mut store = FailSetStore::failing_remove(inner);
        let result = crate::do_brk(&mut store, 0x1000, crate::DEFAULT_MAX_MAP_COUNT);
        std::println!(
            "brk_failure result={result:#x} brk={:#x} map_count={}",
            store.inner.brk,
            store.inner.map_count
        );
        assert_eq!(result, 0x1800);
        assert_eq!(store.inner.brk, 0x1800);
        assert_eq!(store.inner.map_count, 1);
    }
}
