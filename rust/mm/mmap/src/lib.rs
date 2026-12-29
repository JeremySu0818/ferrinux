//! `struct vm_area_struct` / `struct mm_struct`
//! value model (include/linux/mm_types.h) and the
//! `do_mmap()` validation + `mmap_region()`
//! insertion legs (mm/mmap.c). The VMA list is a
//! sorted fixed-capacity array standing in for the
//! Maple Tree. Capacity and mutation behavior differ. Page-fault handling,
//! `f_op->mmap`, and `get_unmapped_area` arch
//! refinements are recorded absences.
//!
//! `no_std`, `forbid(unsafe_code)`.

#![no_std]
#![forbid(unsafe_code)]

pub mod slab_mm;

/// `PAGE_SHIFT` / `PAGE_SIZE` (x86-64 baseline).
pub const PAGE_SHIFT: u32 = 12;
pub const PAGE_SIZE: u64 = 1 << PAGE_SHIFT;
/// `PAGE_ALIGN()` (include/linux/mm.h): wrapping,
/// as the C unsigned arithmetic does.
pub const fn page_align(addr: u64) -> u64 {
    addr.wrapping_add(PAGE_SIZE - 1) & !(PAGE_SIZE - 1)
}

/// `PROT_*` (uapi/asm-generic/mman-common.h).
pub const PROT_NONE: u32 = 0;
pub const PROT_READ: u32 = 0x1;
pub const PROT_WRITE: u32 = 0x2;
pub const PROT_EXEC: u32 = 0x4;
pub const PROT_SEM: u32 = 0x8;
pub const PROT_GROWSDOWN: u32 = 0x0100_0000;
pub const PROT_GROWSUP: u32 = 0x0200_0000;
/// `MAP_*` (uapi/linux/mman.h, asm-generic).
pub const MAP_SHARED: u32 = 0x01;
pub const MAP_PRIVATE: u32 = 0x02;
pub const MAP_TYPE: u32 = 0x0f;
pub const MAP_FIXED: u32 = 0x10;
pub const MAP_ANONYMOUS: u32 = 0x20;
pub const MAP_DENYWRITE: u32 = 0x0800;
pub const MAP_NORESERVE: u32 = 0x4000;
pub const MAP_GROWSDOWN: u32 = 0x0100;
pub const MAP_LOCKED: u32 = 0x2000;
pub const MAP_HUGETLB: u32 = 0x040000;
pub const MAP_FIXED_NOREPLACE: u32 = 0x100000;
pub const MAP_POPULATE: u32 = 0x008000;
pub const MAP_NONBLOCK: u32 = 0x010000;
/// `MAP_ABOVE4G` (arch/x86/include/uapi/asm/mman.h).
pub const MAP_ABOVE4G: u32 = 0x200000;
/// `SZ_4G` low limit for `MAP_ABOVE4G`.
pub const SZ_4G: u64 = 1 << 32;
/// `MAP_32BIT` (arch/x86/include/uapi/asm/mman.h).
pub const MAP_32BIT: u32 = 0x40;
/// `MAP_32BIT` search window
/// (arch/x86/kernel/sys_x86_64.c `find_start_end`).
pub const MAP_32BIT_BEGIN: u64 = 0x4000_0000;
pub const MAP_32BIT_END: u64 = 0x8000_0000;
/// `DEFAULT_MAX_MAP_COUNT` (include/linux/mm.h).
pub const DEFAULT_MAX_MAP_COUNT: usize = 0xffff - 5;
/// `MAX_VMAS` (logical model capacity for new mappings).
pub const MAX_VMAS: usize = 64;
/// Temporary slot storage for the two boundary splits.  This does not raise
/// the logical mapping limit; it lets a completed split survive a later error.
pub const VMA_STORAGE_CAP: usize = MAX_VMAS + 2;

/// `VM_*` flag bits (include/linux/mm.h).
pub const VM_READ: u64 = 1 << 0;
pub const VM_WRITE: u64 = 1 << 1;
pub const VM_EXEC: u64 = 1 << 2;
pub const VM_SHARED: u64 = 1 << 3;
pub const VM_MAYREAD: u64 = 1 << 4;
pub const VM_MAYWRITE: u64 = 1 << 5;
pub const VM_MAYEXEC: u64 = 1 << 6;
pub const VM_MAYSHARE: u64 = 1 << 7;
pub const VM_GROWSDOWN: u64 = 1 << 8;
pub const VM_PFNMAP: u64 = 1 << 10;
pub const VM_IO: u64 = 1 << 14;
pub const VM_NORESERVE: u64 = 1 << 21;
pub const VM_HUGETLB: u64 = 1 << 22;
pub const VM_LOCKONFAULT: u64 = 1 << 19;
pub const VM_LOCKED: u64 = 1 << 13;
pub const VM_ACCOUNT: u64 = 1 << 20;
pub const VM_DONTEXPAND: u64 = 1 << 18;
pub const VM_DONTDUMP: u64 = 1 << 26;
pub const VM_SOFTDIRTY: u64 = 1 << 27;
/// Sticky flags represented by this model.  `VM_MAYBE_GUARD` is not modeled.
pub(crate) const VM_STICKY_FLAGS: u64 = VM_SOFTDIRTY;

pub(crate) fn vma_flags_mergeable(a: u64, b: u64) -> bool {
    (a & !VM_STICKY_FLAGS) == (b & !VM_STICKY_FLAGS)
}

pub(crate) fn vma_merged_flags(a: u64, b: u64) -> u64 {
    a | b
}

pub const VM_MERGEABLE: u64 = 1 << 31;
pub const VM_SEQ_READ: u64 = 1 << 15;
pub const VM_RAND_READ: u64 = 1 << 16;
pub const VM_DONTCOPY: u64 = 1 << 17;
pub const VM_WIPEONFORK: u64 = 1 << 25;
/// `VM_SPECIAL` (include/linux/mm.h): the
/// model has no `VM_MIXEDMAP`, so only the
/// `VM_IO` / `VM_DONTEXPAND` / `VM_PFNMAP`
/// legs.
pub const VM_SPECIAL: u64 = VM_IO | VM_DONTEXPAND | VM_PFNMAP;
/// `VM_ACCESS_FLAGS` (include/linux/mm.h).
pub const VM_ACCESS_FLAGS: u64 = VM_READ | VM_WRITE | VM_EXEC;
/// `VM_MAY_ACCESS` (include/linux/mm.h).
pub const VM_MAY_ACCESS: u64 = VM_MAYREAD | VM_MAYWRITE | VM_MAYEXEC;

/// `struct vm_area_struct` value model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VmArea {
    pub vm_start: u64,
    pub vm_end: u64,
    pub vm_flags: u64,
    pub vm_pgoff: u64,
    /// The backing file handle (0 = anonymous).
    pub vm_file: usize,
    pub allocated: bool,
    /// A private anonymous mapping known to have no anon_vma. A file
    /// handle of zero alone cannot establish this for imported records.
    pub unfaulted_anon: bool,
}

/// A target record marked for removal by `do_munmap`.  The record remains
/// alive in the store until the successful range-clear commit.  `address` is
/// `None` for inline stores and the backing object address for slab stores;
/// `slot` and `remaining` let the caller validate and remove in list order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetachedVma {
    pub vma: VmArea,
    pub address: Option<u64>,
    pub slot: usize,
    pub remaining: usize,
}

/// `struct mm_struct` value model.
#[derive(Clone, Debug)]
pub struct MmStruct {
    pub vmas: [Option<VmArea>; VMA_STORAGE_CAP],
    pub map_count: usize,
    /// `mm->brk` / `mm->start_brk` (mm/mmap.c).
    pub brk: u64,
    pub start_brk: u64,
    /// `mm->locked_vm` (pages, mm/mlock.c).
    pub locked_vm: u64,
    /// `mmap_base` (x86-64: the top-down start).
    pub mmap_base: u64,
    /// `task_size` (the user address-space limit).
    pub task_size: u64,
}

impl Default for MmStruct {
    fn default() -> Self {
        MmStruct {
            vmas: core::array::from_fn(|_| None),
            map_count: 0,
            brk: 0,
            start_brk: 0,
            locked_vm: 0,
            mmap_base: 0x0000_7fff_ffff_0000,
            task_size: 0x0000_8000_0000_0000,
        }
    }
}

impl MmStruct {
    /// `find_vma()` (mm/mmap.c): the first VMA with
    /// `vm_end > addr`, if any.
    pub fn find_vma(&self, addr: u64) -> Option<&VmArea> {
        self.vmas.iter().flatten().find(|v| v.vm_end > addr)
    }

    /// `find_vma_intersection()` (mm/mmap.c): the
    /// first VMA overlapping `[start, end)`.
    pub fn find_vma_intersection(&self, start: u64, end: u64) -> Option<usize> {
        self.vmas.iter().position(|slot| {
            slot.as_ref()
                .is_some_and(|v| v.vm_start < end && start < v.vm_end)
        })
    }
}

/// The VMA-store surface the `do_mmap` family operates on.
/// `MmStruct` keeps records in an inline array; `SlabMmStruct`
/// keeps them in SLUB backing behind a handle -> address map.
/// `find_vma` returns a `VmArea` by value so backing stores (which
/// cannot lend a reference into backing) implement it directly.
pub trait VmaStore {
    fn map_count(&self) -> usize;
    fn task_size(&self) -> u64;
    fn mmap_base(&self) -> u64;
    fn add_locked_vm(&mut self, delta: i64);
    fn find_vma(&self, addr: u64) -> Option<VmArea>;
    /// Checked VMA lookup for callers that must not hide backing read errors.
    fn try_find_vma(&self, addr: u64) -> Result<Option<VmArea>, i32> {
        Ok(self.find_vma(addr))
    }
    fn find_vma_intersection(&self, start: u64, end: u64) -> Option<usize>;
    /// Checked intersection lookup for callers that must not treat a backing
    /// read failure as an empty range. External stores retain compatibility
    /// behavior by default; the slab store overrides it.
    fn try_find_vma_intersection(&self, start: u64, end: u64) -> Result<Option<usize>, i32> {
        Ok(self.find_vma_intersection(start, end))
    }
    fn for_each_vma(&self, f: &mut dyn FnMut(&VmArea));
    /// Checked iteration for callers that must not skip unreadable records.
    fn try_for_each_vma(&self, f: &mut dyn FnMut(&VmArea)) -> Result<(), i32> {
        self.for_each_vma(f);
        Ok(())
    }
    /// Insert with the `vma_merge` prev/next merge legs
    /// (`insert_region`); callers reject overlaps first.
    fn insert_region(
        &mut self,
        start: u64,
        end: u64,
        flags: u64,
        pgoff: u64,
        file: usize,
    ) -> Result<u64, i32> {
        self.insert_mapping(mapping(start, end, flags, pgoff, file), None)
    }
    /// Insert the complete record. When copying a retained anonymous VMA,
    /// exclude its start address from both neighbor merge candidates.
    fn insert_mapping(&mut self, vma: VmArea, exclude: Option<u64>) -> Result<u64, i32>;
    /// Commit a fixed replacement after gathering overlaps. Inline stores
    /// need no separate backing object. Backed stores must allocate before
    /// releasing any target when no neighbor can absorb the mapping.
    fn replace_mapping(&mut self, vma: VmArea, targets: &[Option<DetachedVma>]) -> Result<(), i32> {
        release_targets(self, targets)?;
        self.insert_mapping(vma, None)?;
        Ok(())
    }
    /// Rebuild the store from a dense, sorted VMA list.
    fn replace_all(&mut self, vmas: &[VmArea]) -> Result<(), i32>;
    /// The record at slot `idx`, by value.
    fn get(&self, idx: usize) -> Option<VmArea>;
    /// Checked record access for paths that must not hide backing read errors.
    fn try_get(&self, idx: usize) -> Result<Option<VmArea>, i32> {
        Ok(self.get(idx))
    }
    /// Replace the record at slot `idx`.
    fn set(&mut self, idx: usize, vma: VmArea) -> bool;
    /// Remove the slot at `idx`, freeing its backing object.
    fn remove_at(&mut self, idx: usize) -> bool;
    /// Split the VMA at slot `idx` at `addr`; returns the right slot.
    fn split_vma(&mut self, idx: usize, addr: u64) -> Result<usize, i32>;
    /// Temporary end-boundary split used by `do_munmap`.  External stores
    /// retain their existing right-split behavior by default; in-tree stores
    /// override it to use the separate temporary storage capacity.
    fn split_vma_above(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
        self.split_vma(idx, addr)
    }
    /// Split at the start boundary (`new_below=1`): allocate a new left
    /// record and keep the original object on the right.  The default is an
    /// explicit unsupported-operation error for external stores that have not
    /// migrated; in-tree stores override it.
    fn split_vma_below(&mut self, _idx: usize, _addr: u64) -> Result<usize, i32> {
        Err(-38) // -ENOSYS
    }
    /// Mark a record for deferred removal without freeing its backing object.
    fn detached_record(&self, idx: usize) -> Result<DetachedVma, i32> {
        let vma = self.get(idx).ok_or(-12)?;
        Ok(DetachedVma {
            vma,
            address: None,
            slot: idx,
            remaining: 0,
        })
    }
    /// Validate a marked record immediately before its ordered removal.
    fn validate_detached(&self, idx: usize, expected: &DetachedVma) -> Result<(), i32> {
        if expected.address.is_some() {
            return Err(-12);
        }
        match self.get(idx) {
            Some(vma) if vma == expected.vma => Ok(()),
            _ => Err(-12),
        }
    }
    fn brk(&self) -> u64;
    fn set_brk(&mut self, brk: u64);
    fn start_brk(&self) -> u64;
    fn locked_vm(&self) -> u64;

    /// `vma_merge` pass: adjacent VMAs with identical flags and
    /// file, contiguous `pgoff`, and no special flags coalesce.
    fn merge_adjacent(&mut self) {
        let mut i = 0;
        while i + 1 < self.map_count() {
            let (Some(a), Some(b)) = (self.get(i), self.get(i + 1)) else {
                i += 1;
                continue;
            };
            if a.vm_end == b.vm_start
                && vma_flags_mergeable(a.vm_flags, b.vm_flags)
                && a.vm_file == b.vm_file
                && a.vm_flags & VM_SPECIAL == 0
                && a.vm_pgoff + ((a.vm_end - a.vm_start) >> PAGE_SHIFT) == b.vm_pgoff
            {
                self.set(
                    i,
                    VmArea {
                        vm_end: b.vm_end,
                        vm_flags: vma_merged_flags(a.vm_flags, b.vm_flags),
                        unfaulted_anon: a.unfaulted_anon && b.unfaulted_anon,
                        ..a
                    },
                );
                self.remove_at(i + 1);
            } else {
                i += 1;
            }
        }
    }

    /// Checked form of the adjacent-VMA merge pass.  External stores retain
    /// the compatibility behavior by default; the slab store overrides it to
    /// propagate read, write, and removal failures.
    fn try_merge_adjacent(&mut self) -> Result<(), i32> {
        self.merge_adjacent();
        Ok(())
    }

    /// Checked merge limited to adjacent pairs touching `[start, end)`.
    /// External stores retain compatibility by using the global pass.
    fn try_merge_adjacent_range(&mut self, start: u64, end: u64) -> Result<(), i32> {
        let _ = (start, end);
        self.try_merge_adjacent()
    }
}

impl VmaStore for MmStruct {
    fn map_count(&self) -> usize {
        self.map_count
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
        self.find_vma(addr).copied()
    }
    fn find_vma_intersection(&self, start: u64, end: u64) -> Option<usize> {
        MmStruct::find_vma_intersection(self, start, end)
    }
    fn for_each_vma(&self, f: &mut dyn FnMut(&VmArea)) {
        for v in self.vmas.iter().flatten() {
            f(v);
        }
    }
    fn try_merge_adjacent(&mut self) -> Result<(), i32> {
        self.try_merge_adjacent_range(0, u64::MAX)
    }
    fn try_merge_adjacent_range(&mut self, start: u64, end: u64) -> Result<(), i32> {
        let mut i = 0;
        while i + 1 < self.map_count {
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
                && a.vm_pgoff + ((a.vm_end - a.vm_start) >> PAGE_SHIFT) == b.vm_pgoff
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
                    let _ = self.set(i, a);
                    return Err(-12);
                }
            } else {
                i += 1;
            }
        }
        Ok(())
    }
    fn insert_mapping(&mut self, vma: VmArea, exclude: Option<u64>) -> Result<u64, i32> {
        if !merge_new_range(self, vma, exclude)? {
            if self.map_count >= MAX_VMAS {
                return Err(-12);
            }
            let pos = self.vmas[..self.map_count]
                .partition_point(|slot| slot.is_some_and(|v| v.vm_start < vma.vm_start));
            self.vmas.copy_within(pos..self.map_count, pos + 1);
            self.vmas[pos] = Some(vma);
            self.map_count += 1;
        }
        Ok(vma.vm_start)
    }
    fn replace_all(&mut self, vmas: &[VmArea]) -> Result<(), i32> {
        if vmas.len() > MAX_VMAS {
            return Err(-12);
        }
        self.vmas = core::array::from_fn(|i| vmas.get(i).copied());
        self.map_count = vmas.len();
        Ok(())
    }
    fn get(&self, idx: usize) -> Option<VmArea> {
        self.vmas.get(idx).copied().flatten()
    }
    fn set(&mut self, idx: usize, vma: VmArea) -> bool {
        match self.vmas.get_mut(idx) {
            Some(slot) => {
                *slot = Some(vma);
                true
            }
            None => false,
        }
    }
    fn remove_at(&mut self, idx: usize) -> bool {
        if idx >= self.map_count {
            return false;
        }
        for j in idx..self.map_count - 1 {
            self.vmas[j] = self.vmas[j + 1].take();
        }
        self.vmas[self.map_count - 1] = None;
        self.map_count -= 1;
        true
    }
    fn split_vma(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
        split_vma(self, idx, addr)
    }
    fn split_vma_above(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
        split_vma_with_cap(self, idx, addr, VMA_STORAGE_CAP)
    }
    fn split_vma_below(&mut self, idx: usize, addr: u64) -> Result<usize, i32> {
        if idx >= self.map_count {
            return Err(-22);
        }
        let Some(v) = self.vmas[idx] else {
            return Err(-22);
        };
        if addr <= v.vm_start || addr >= v.vm_end {
            return Err(-22);
        }
        if self.map_count >= VMA_STORAGE_CAP {
            return Err(-12);
        }
        let left = VmArea { vm_end: addr, ..v };
        let right = VmArea {
            vm_start: addr,
            vm_pgoff: v.vm_pgoff + ((addr - v.vm_start) >> PAGE_SHIFT),
            ..v
        };
        // The inline store has no fallible backing allocation.  Prepare both
        // values, then commit the new left record and original right record.
        for j in (idx + 1..=self.map_count).rev() {
            self.vmas[j] = self.vmas[j - 1].take();
        }
        self.vmas[idx] = Some(left);
        self.vmas[idx + 1] = Some(right);
        self.map_count += 1;
        Ok(idx)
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
}

/// `get_unmapped_area()` first-fit (mm/mmap.c):
/// from `mmap_base` upward, return the first
/// page-aligned gap of at least `len`. The
/// `hint` is rounded to a page boundary first.
/// Top-down search (`__get_unmapped_area`,
/// `VM_UNMAPPED_AREA_TOPDOWN`): the highest
/// page-aligned gap of at least `len` below
/// `mmap_base`, returned top-aligned.
fn get_unmapped_area_topdown<S: VmaStore>(mm: &S, len: u64) -> Option<u64> {
    let mut best: Option<u64> = None;
    let mut gap_start = PAGE_SIZE;
    if mm
        .try_for_each_vma(&mut |v| {
            if v.vm_start >= gap_start && v.vm_start - gap_start >= len {
                best = Some(page_align(v.vm_start - len));
            }
            gap_start = gap_start.max(v.vm_end);
        })
        .is_err()
    {
        return None;
    }
    if mm.mmap_base() > gap_start && mm.mmap_base() - gap_start >= len {
        best = Some(page_align(mm.mmap_base() - len));
    }
    best
}

pub fn get_unmapped_area<S: VmaStore>(mm: &S, hint: u64, len: u64) -> Option<u64> {
    // A zero hint means "no hint": the x86-64
    // top-down search from `mmap_base`.
    if hint == 0 {
        return get_unmapped_area_topdown(mm, len);
    }
    let addr = page_align(hint);
    if addr.checked_add(len).is_none() || addr + len > mm.task_size() {
        return get_unmapped_area_topdown(mm, len);
    }
    match mm.try_find_vma(addr) {
        // The hint fits before the next VMA.
        Ok(None) => Some(addr),
        Ok(Some(v)) if addr + len <= v.vm_start => Some(addr),
        // An overlapping hint goes straight
        // to the top-down search (upstream
        // `__get_unmapped_area` does not scan
        // upward from the hint).
        Ok(Some(_)) => get_unmapped_area_topdown(mm, len),
        Err(_) => None,
    }
}

/// `MAP_32BIT` bottom-up search
/// (arch/x86/kernel/sys_x86_64.c): first-fit
/// from `MAP_32BIT_BEGIN` (0x40000000,
/// unrandomized in this model) up to
/// `MAP_32BIT_END` (0x80000000), skipping
/// existing VMAs.
pub fn get_unmapped_area_32bit<S: VmaStore>(mm: &S, len: u64) -> Option<u64> {
    let mut addr = MAP_32BIT_BEGIN;
    loop {
        if addr.checked_add(len).is_none() || addr + len > MAP_32BIT_END {
            return None;
        }
        match mm.try_find_vma(addr) {
            Ok(None) => return Some(addr),
            Ok(Some(v)) if addr + len <= v.vm_start => return Some(addr),
            Ok(Some(v)) => {
                addr = page_align(v.vm_end);
            }
            Err(_) => return None,
        }
    }
}

/// `mmap_region()` insertion (mm/mmap.c): reject
/// overlaps and a full table, merge with an
/// adjacent VMA when `vma_mergeable`, else
/// insert sorted and bump `map_count`. `flags`
/// are the already-translated `vm_flags`.
pub fn mmap_region<S: VmaStore>(
    mm: &mut S,
    start: u64,
    end: u64,
    flags: u64,
    pgoff: u64,
    file: usize,
) -> Result<u64, i32> {
    install_mapping(mm, mapping(start, end, flags, pgoff, file), None)
}

fn mapping(start: u64, end: u64, flags: u64, pgoff: u64, file: usize) -> VmArea {
    VmArea {
        vm_start: start,
        vm_end: end,
        vm_flags: flags,
        vm_pgoff: pgoff,
        vm_file: file,
        allocated: true,
        unfaulted_anon: false,
    }
}

fn install_mapping<S: VmaStore>(
    mm: &mut S,
    mut vma: VmArea,
    exclude: Option<u64>,
) -> Result<u64, i32> {
    let start = vma.vm_start;
    let end = vma.vm_end;
    if mm.try_find_vma_intersection(start, end)?.is_some() {
        return Err(-12);
    }
    if start >= end {
        return Err(-22);
    }
    if vma.vm_flags & VM_SPECIAL != 0 {
        vma.vm_flags &= !VM_LOCKED;
    }
    mm.insert_mapping(vma, exclude)?;
    if vma.vm_flags & VM_LOCKED != 0 {
        mm.add_locked_vm(((end - start) >> PAGE_SHIFT) as i64);
    }
    Ok(start)
}

// copy_vma may keep the source immediately before or after the new
// range. Exclude that owner only, leaving the other neighbor eligible.
fn merge_new_range<S: VmaStore>(
    mm: &mut S,
    vma: VmArea,
    exclude: Option<u64>,
) -> Result<bool, i32> {
    let mut left = None;
    let mut right = None;
    for i in 0..mm.map_count() {
        let Some(v) = mm.try_get(i)? else { continue };
        if Some(v.vm_start) == exclude {
            continue;
        }
        if can_join(v, vma) {
            left = Some((i, v));
        } else if can_join(vma, v) {
            right = Some((i, v));
        }
    }
    if let Some((i, prev)) = left {
        let mut merged = VmArea {
            vm_end: vma.vm_end,
            vm_flags: vma_merged_flags(prev.vm_flags, vma.vm_flags),
            unfaulted_anon: prev.unfaulted_anon && vma.unfaulted_anon,
            ..prev
        };
        if let Some((j, next)) = right {
            merged.vm_end = next.vm_end;
            merged.vm_flags = vma_merged_flags(merged.vm_flags, next.vm_flags);
            merged.unfaulted_anon &= next.unfaulted_anon;
            expand_neighbor(mm, i, prev, merged, j, None)?;
        } else if !mm.set(i, merged) {
            return Err(-12);
        }
        return Ok(true);
    }
    if let Some((i, next)) = right {
        let merged = VmArea {
            vm_start: vma.vm_start,
            vm_pgoff: vma.vm_pgoff,
            vm_flags: vma_merged_flags(next.vm_flags, vma.vm_flags),
            unfaulted_anon: next.unfaulted_anon && vma.unfaulted_anon,
            ..next
        };
        if !mm.set(i, merged) {
            return Err(-12);
        }
        return Ok(true);
    }
    Ok(false)
}

/// Translate `prot` / `flags` into `vm_flags`
/// (`calc_vm_prot_bits` + `calc_vm_flag_bits` +
/// the `do_mmap` MAY* / SHARED legs): access
/// bits from `prot`, all three `MAY*` bits
/// always, `VM_SHARED`/`VM_MAYSHARE` only for
/// `MAP_SHARED`.
pub fn vm_flags_from(prot: u32, flags: u32) -> u64 {
    let mut vm_flags = 0;
    if prot & PROT_READ != 0 {
        vm_flags |= VM_READ;
    }
    if prot & PROT_WRITE != 0 {
        vm_flags |= VM_WRITE;
    }
    if prot & PROT_EXEC != 0 {
        vm_flags |= VM_EXEC;
    }
    vm_flags |= VM_MAYREAD | VM_MAYWRITE | VM_MAYEXEC;
    if flags & MAP_SHARED != 0 {
        vm_flags |= VM_SHARED | VM_MAYSHARE;
    }
    if flags & MAP_GROWSDOWN != 0 {
        vm_flags |= VM_GROWSDOWN;
    }
    if flags & MAP_LOCKED != 0 {
        vm_flags |= VM_LOCKED;
    }
    if flags & MAP_HUGETLB != 0 {
        vm_flags |= VM_HUGETLB;
    }
    // `MAP_NORESERVE` sets `VM_NORESERVE` unless
    // `sysctl_overcommit_memory == OVERCOMMIT_NEVER`
    // (mm/mmap.c:563); the model assumes the
    // default overcommit policy.
    if flags & MAP_NORESERVE != 0 {
        vm_flags |= VM_NORESERVE;
    }
    vm_flags
}

/// `do_vmi_munmap()` (mm/vma.c:1751): unaligned
/// start, out-of-range, or a zero-length aligned
/// range is `-EINVAL`; a range with no overlapping
/// VMA is a successful no-op. Overlapping VMAs
/// are removed, or split/trimmed at the range
/// boundaries (`do_vmi_align_munmap` model).
pub fn do_munmap<S: VmaStore>(mm: &mut S, start: u64, len: u64) -> Result<(), i32> {
    clear_range(mm, start, len, None)
}

fn clear_range<S: VmaStore>(
    mm: &mut S,
    start: u64,
    len: u64,
    replacement: Option<VmArea>,
) -> Result<(), i32> {
    if start & (PAGE_SIZE - 1) != 0
        || start > mm.task_size()
        || len > mm.task_size().saturating_sub(start)
    {
        return Err(-22); // -EINVAL
    }
    let end = start.checked_add(page_align(len)).ok_or(-22)?;
    if end == start {
        return Err(-22);
    }

    // Determine the boundary operations before changing the store.  The
    // same-VMA interior check is the pinned map-count gate; temporary split
    // storage is separate and may hold two completed boundary records.
    let mut first = None;
    let mut end_split = false;
    let mut changed = false;
    for i in 0..mm.map_count() {
        let Some(v) = mm.try_get(i)? else {
            continue;
        };
        if v.vm_end <= start || v.vm_start >= end {
            continue;
        }
        changed = true;
        if first.is_none() {
            first = Some((i, v));
        }
        if v.vm_end > end {
            end_split = true;
        }
    }
    if !changed {
        return Ok(()); // No overlap: successful no-op, state untouched.
    }
    let (first_idx, first_v) = first.ok_or(-12)?;
    let start_split = first_v.vm_start < start;
    let first_end_split = first_v.vm_end > end;
    if start_split && first_end_split && mm.map_count() >= MAX_VMAS {
        return Err(-12);
    }
    let splits = start_split as usize + end_split as usize;
    if mm.map_count() + splits > VMA_STORAGE_CAP {
        return Err(-12);
    }

    // __split_vma(new_below=1) allocates the left record and leaves the
    // original object on the right.  A failure here leaves the original
    // state intact; a later failure keeps this completed split.
    let mut target_start = first_idx;
    if start_split {
        mm.split_vma_below(first_idx, start)?;
        target_start = first_idx + 1;
    }

    // __split_vma(new_below=0) allocates the right record before trimming the
    // original left record.  Earlier splits and all unmarked objects remain
    // alive if this operation fails.
    if end_split {
        let mut end_idx = None;
        for i in target_start..mm.map_count() {
            let Some(v) = mm.try_get(i)? else {
                continue;
            };
            if v.vm_end <= start {
                continue;
            }
            if v.vm_start >= end {
                break;
            }
            if v.vm_end > end {
                end_idx = Some(i);
                break;
            }
        }
        mm.split_vma_above(end_idx.ok_or(-12)?, end)?;
    }

    // Mark every target in address order without freeing its object.  If a
    // later operation fails, these records simply remain attached, which is
    // the model's reattach path and preserves all completed splits.
    let mut detached: [Option<DetachedVma>; VMA_STORAGE_CAP] = core::array::from_fn(|_| None);
    let mut detached_len = 0usize;

    for i in 0..mm.map_count() {
        let Some(v) = mm.try_get(i)? else {
            continue;
        };
        if v.vm_end <= start || v.vm_start >= end {
            continue;
        }
        if detached_len >= VMA_STORAGE_CAP {
            return Err(-12);
        }
        detached[detached_len] = Some(mm.detached_record(i)?);
        detached_len += 1;
    }
    if detached_len == 0 {
        return Err(-12);
    }
    for (i, d) in detached[..detached_len].iter_mut().enumerate() {
        let d = d.as_mut().ok_or(-12)?;
        d.remaining = detached_len - i;
    }

    // Validate every marked object before the first irreversible removal.
    // The active slot map is the model's range-clear representation; Maple
    // Tree, page-table and userfaultfd effects remain separate obligations.
    for d in detached[..detached_len].iter().flatten() {
        mm.validate_detached(d.slot, d)?;
    }

    let targets = &detached[..detached_len];
    if let Some(vma) = replacement {
        mm.replace_mapping(vma, targets)?;
        if vma.vm_flags & VM_LOCKED != 0 {
            mm.add_locked_vm((len >> PAGE_SHIFT) as i64);
        }
        return Ok(());
    }
    release_targets(mm, targets)
}

fn release_targets<S: VmaStore + ?Sized>(
    mm: &mut S,
    targets: &[Option<DetachedVma>],
) -> Result<(), i32> {
    // Remove in address order.  Each earlier removal shifts later slots left,
    // so adjust the saved index and validate identity again before freeing.
    for (released, target) in targets.iter().enumerate() {
        let d = target.as_ref().ok_or(-12)?;
        let current = d.slot.checked_sub(released).ok_or(-12)?;
        mm.validate_detached(current, d)?;
        if !mm.remove_at(current) {
            return Err(-12);
        }
        // A failed later release must not leave a charge for a freed VMA.
        if d.vma.vm_flags & VM_LOCKED != 0 {
            mm.add_locked_vm(-(((d.vma.vm_end - d.vma.vm_start) >> PAGE_SHIFT) as i64));
        }
    }
    Ok(())
}

/// `split_vma()` (mm/vma.c): split the VMA at
/// `addr`, inserting a clone for the right part
/// with `vm_pgoff` advanced. Returns the index of
/// the new right part.
fn split_vma_with_cap(mm: &mut MmStruct, idx: usize, addr: u64, cap: usize) -> Result<usize, i32> {
    if idx >= mm.map_count {
        return Err(-22);
    }
    let Some(v) = mm.vmas[idx] else {
        return Err(-22);
    };
    if addr <= v.vm_start || addr >= v.vm_end {
        return Err(-22);
    }
    if mm.map_count >= cap {
        return Err(-12);
    }
    for i in (idx + 1..mm.map_count).rev() {
        mm.vmas[i + 1] = mm.vmas[i].take();
    }
    let mut right = v;
    right.vm_start = addr;
    right.vm_pgoff += (addr - v.vm_start) >> PAGE_SHIFT;
    mm.vmas[idx].as_mut().unwrap().vm_end = addr;
    mm.vmas[idx + 1] = Some(right);
    mm.map_count += 1;
    Ok(idx + 1)
}

fn split_vma(mm: &mut MmStruct, idx: usize, addr: u64) -> Result<usize, i32> {
    split_vma_with_cap(mm, idx, addr, MAX_VMAS)
}

fn can_join(left: VmArea, right: VmArea) -> bool {
    left.vm_end == right.vm_start
        && left.vm_flags & VM_SPECIAL == 0
        && left.vm_file == right.vm_file
        && vma_flags_mergeable(left.vm_flags, right.vm_flags)
        && left
            .vm_pgoff
            .wrapping_add((left.vm_end - left.vm_start) >> PAGE_SHIFT)
            == right.vm_pgoff
}

// Expand one neighbor and shrink or release the other record. Both stores
// keep the original slot attached on a failed removal. Restore the expanded
// record before returning so the two ranges cannot overlap on retry.
fn expand_neighbor<S: VmaStore>(
    mm: &mut S,
    target: usize,
    original: VmArea,
    expanded: VmArea,
    other: usize,
    remainder: Option<VmArea>,
) -> Result<(), i32> {
    if !mm.set(target, expanded) {
        return Err(-12);
    }
    let committed = match remainder {
        Some(vma) => mm.set(other, vma),
        None => mm.remove_at(other),
    };
    if !committed {
        if !mm.set(target, original) {
            return Err(-12);
        }
        return Err(-12);
    }
    Ok(())
}

// vma_modify considers only the immediate neighbors of the changed part.
// Return the slot and end of the surviving mapping, including any right merge.
fn vma_modify_flags<S: VmaStore>(
    mm: &mut S,
    mut i: usize,
    v: VmArea,
    start: u64,
    end: u64,
    flags: u64,
    split_oom: i32,
) -> Result<(usize, u64), i32> {
    if flags == v.vm_flags {
        return Ok((i, v.vm_end));
    }
    let part = VmArea {
        vm_start: start,
        vm_end: end,
        vm_pgoff: v.vm_pgoff.wrapping_add((start - v.vm_start) >> PAGE_SHIFT),
        vm_flags: flags,
        ..v
    };
    let left = if start == v.vm_start && i > 0 {
        mm.try_get(i - 1)?.filter(|&prev| can_join(prev, part))
    } else {
        None
    };
    let right = if end == v.vm_end && i + 1 < mm.map_count() {
        mm.try_get(i + 1)?.filter(|&next| can_join(part, next))
    } else {
        None
    };
    if left.is_none() && right.is_none() {
        // madvise translates allocation failure to EAGAIN. Store errors
        // outside the split are model failures and keep their own errno.
        let split_error = |e| if e == -12 { split_oom } else { e };
        if start > v.vm_start {
            // split_vma(new_below=1) keeps the original object above
            // the boundary. Unlike munmap it cannot use temporary slots.
            if mm.map_count() >= MAX_VMAS {
                return Err(split_oom);
            }
            mm.split_vma_below(i, start).map_err(split_error)?;
            i += 1;
        }
        if end < v.vm_end {
            mm.split_vma(i, end).map_err(split_error)?;
        }
        if !mm.set(i, part) {
            return Err(-12);
        }
        return Ok((i, end));
    }

    // vma_complete releases middle then next. Unlike Linux, the backing
    // pool can reject a free. Verify both owners and the release count
    // before either removal becomes irreversible, as in do_munmap.
    if let (Some(_), Some(next)) = (left, right) {
        let mut middle = mm.detached_record(i)?;
        let mut tail = mm.detached_record(i + 1)?;
        if middle.vma != v || tail.vma != next {
            return Err(-12);
        }
        middle.remaining = 2;
        tail.remaining = 1;
        mm.validate_detached(i, &middle)?;
        mm.validate_detached(i + 1, &tail)?;
    }

    // The model retains completed permission/advice changes on release
    // failure. Lock flags must instead stay paired with the caller's charge.
    let lock_change = (flags ^ v.vm_flags) & (VM_LOCKED | VM_LOCKONFAULT) != 0;
    if !lock_change && start == v.vm_start && end == v.vm_end && !mm.set(i, part) {
        return Err(-12);
    }
    if let Some(prev) = left {
        let expanded = VmArea {
            vm_end: end,
            vm_flags: vma_merged_flags(prev.vm_flags, part.vm_flags),
            unfaulted_anon: prev.unfaulted_anon && part.unfaulted_anon,
            ..prev
        };
        let remainder = (end < v.vm_end).then_some(VmArea {
            vm_start: end,
            vm_pgoff: v.vm_pgoff.wrapping_add((end - v.vm_start) >> PAGE_SHIFT),
            ..v
        });
        expand_neighbor(mm, i - 1, prev, expanded, i, remainder)?;
        if let Some(next) = right {
            // Removing the middle moved next into its slot.
            let both = VmArea {
                vm_end: next.vm_end,
                vm_flags: vma_merged_flags(expanded.vm_flags, next.vm_flags),
                unfaulted_anon: expanded.unfaulted_anon && next.unfaulted_anon,
                ..expanded
            };
            expand_neighbor(mm, i - 1, expanded, both, i, None)?;
            return Ok((i - 1, both.vm_end));
        }
        return Ok((i - 1, end));
    }
    let next = right.ok_or(-12)?;
    let expanded = VmArea {
        vm_start: start,
        vm_pgoff: part.vm_pgoff,
        vm_flags: vma_merged_flags(part.vm_flags, next.vm_flags),
        unfaulted_anon: part.unfaulted_anon && next.unfaulted_anon,
        ..next
    };
    let remainder = (start > v.vm_start).then_some(VmArea { vm_end: start, ..v });
    expand_neighbor(mm, i + 1, next, expanded, i, remainder)?;
    Ok((i + usize::from(remainder.is_some()), expanded.vm_end))
}

/// `do_mprotect_pkey()` (mm/mprotect.c:871) with
/// `pkey == -1`: grow-bit and alignment validation,
/// `arch_validate_prot`, first-VMA coverage, then
/// per-VMA access-bit changes (split at the range
/// boundaries; a `prot` bit without its `MAY*`
/// bit is `-EACCES`).
#[allow(clippy::too_many_arguments)] // the pinned do_mprotect_pkey context
pub fn do_mprotect<S: VmaStore>(
    mm: &mut S,
    start: u64,
    len: u64,
    prot: u32,
    read_implies_exec: bool,
) -> Result<(), i32> {
    let grows = prot & (PROT_GROWSDOWN | PROT_GROWSUP);
    if grows == (PROT_GROWSDOWN | PROT_GROWSUP) {
        return Err(-22); // -EINVAL
    }
    if start & (PAGE_SIZE - 1) != 0 {
        return Err(-22);
    }
    if len == 0 {
        return Ok(());
    }
    let len = page_align(len);
    let end = start.checked_add(len).ok_or(-12)?;
    if end <= start {
        return Err(-12);
    }
    let prot = prot & !(PROT_GROWSDOWN | PROT_GROWSUP);
    if prot & !(PROT_READ | PROT_WRITE | PROT_EXEC | PROT_SEM) != 0 {
        return Err(-22);
    }
    let Some(first) = mm.try_find_vma(start)? else {
        return Err(-12);
    };
    if first.vm_start >= end || (grows == 0 && first.vm_start > start) {
        return Err(-12);
    }
    let mut cursor = start;
    if grows == PROT_GROWSDOWN {
        if first.vm_flags & VM_GROWSDOWN == 0 {
            return Err(-22);
        }
        cursor = first.vm_start;
    } else if grows == PROT_GROWSUP {
        // x86-64 has no upward-growing VMAs.
        return Err(if first.vm_start > start { -12 } else { -22 });
    }
    // Validate every record before the coverage walk or any flag update.  A
    // backing read failure must not leave an earlier VMA modified.
    for i in 0..mm.map_count() {
        mm.try_get(i)?;
    }
    let requested = vm_flags_from(prot, 0) & VM_ACCESS_FLAGS;
    let mut i = 0;
    while cursor < end {
        while i < mm.map_count() {
            match mm.try_get(i)? {
                Some(v) if v.vm_end <= cursor => i += 1,
                _ => break,
            }
        }
        let Some(v) = mm.try_get(i)? else {
            return Err(-12);
        };
        if v.vm_start > cursor {
            return Err(-12);
        }
        let mut bits = requested;
        if read_implies_exec && prot & PROT_READ != 0 && v.vm_flags & VM_MAYEXEC != 0 {
            bits |= VM_EXEC;
        }
        // Permission checks precede mprotect_fixup and its splits.
        if bits & VM_READ != 0 && v.vm_flags & VM_MAYREAD == 0
            || bits & VM_WRITE != 0 && v.vm_flags & VM_MAYWRITE == 0
            || bits & VM_EXEC != 0 && v.vm_flags & VM_MAYEXEC == 0
        {
            return Err(-13);
        }
        let flags = (v.vm_flags & !VM_ACCESS_FLAGS) | bits;
        let (slot, next) = vma_modify_flags(mm, i, v, cursor, v.vm_end.min(end), flags, -12)?;
        cursor = next;
        i = slot + 1;
    }
    Ok(())
}

/// `MREMAP_*` (uapi/linux/mman.h).
pub const MREMAP_MAYMOVE: u32 = 1;
pub const MREMAP_FIXED: u32 = 2;
pub const MREMAP_DONTUNMAP: u32 = 4;

#[derive(Clone, Copy, Default)]
struct RemapSegment {
    source_start: u64,
    source_len: u64,
    target_offset: u64,
}

// dontunmap_complete runs for fixed moves and for a selected hint.
// mmap_region charged the copy using the original flags. Linux accounts
// after clearing the source lock mask, so reverse that extra charge once.
fn dontunmap_complete<S: VmaStore>(mm: &mut S, addr: u64, len: u64) -> Result<(), i32> {
    for i in 0..mm.map_count() {
        let Some(v) = mm.try_get(i)? else {
            continue;
        };
        if v.vm_start <= addr && addr < v.vm_end {
            let flags = v.vm_flags & !(VM_LOCKED | VM_LOCKONFAULT);
            if flags != v.vm_flags
                && !mm.set(
                    i,
                    VmArea {
                        vm_flags: flags,
                        ..v
                    },
                )
            {
                return Err(-12);
            }
            if v.vm_flags & VM_LOCKED != 0 {
                mm.add_locked_vm(-((len >> PAGE_SHIFT) as i64));
            }
            return Ok(());
        }
    }
    Err(-14)
}

fn remap_source<S: VmaStore>(mm: &S, addr: u64) -> Result<VmArea, i32> {
    mm.try_find_vma(addr)?
        .filter(|v| v.vm_start <= addr && addr < v.vm_end)
        .ok_or(-14)
}

// copy_vma rewrites the offset only before anonymous faults establish
// lineage. DONTUNMAP must leave that source independently addressable.
fn copy_vma<S: VmaStore>(
    mm: &mut S,
    vma: VmArea,
    addr: u64,
    target: u64,
    new_len: u64,
    keep: bool,
) -> Result<(), i32> {
    let unfaulted = vma.unfaulted_anon && vma.vm_file == 0;
    let pgoff = if unfaulted {
        target >> PAGE_SHIFT
    } else {
        vma.vm_pgoff
            .wrapping_add((addr - vma.vm_start) >> PAGE_SHIFT)
    };
    let copy = VmArea {
        vm_start: target,
        vm_end: target.checked_add(new_len).ok_or(-12)?,
        vm_pgoff: pgoff,
        ..vma
    };
    install_mapping(mm, copy, (keep && unfaulted).then_some(vma.vm_start))?;
    Ok(())
}

/// `unmap_source_vma()` is best effort: once the destination copy and its
/// accounting are committed, a cleanup failure does not change `move_vma`'s
/// destination result. Surviving source records and their lock charges remain
/// attached; `do_munmap` updates charges only for records actually removed.
fn unmap_source_vma<S: VmaStore>(mm: &mut S, addr: u64, len: u64) {
    let _ = do_munmap(mm, addr, len);
}

// prep_move_vma rechecks headroom after any destination and tail
// removals. Isolate a locked DONTUNMAP range before copying so clearing
// its lock mask cannot affect pages on either side.
fn move_vma<S: VmaStore>(
    mm: &mut S,
    addr: u64,
    old_len: u64,
    target: u64,
    new_len: u64,
    keep: bool,
) -> Result<(), i32> {
    let mut vma = remap_source(mm, addr)?;
    let pre_split = keep && vma.vm_flags & VM_LOCKED != 0;
    if mm.map_count() > MAX_VMAS - 2 - usize::from(pre_split) {
        return Err(-12);
    }
    if old_len > vma.vm_end - addr {
        return Err(-14);
    }
    if pre_split {
        let mut i = mm
            .try_find_vma_intersection(addr, addr + old_len)?
            .ok_or(-14)?;
        if addr > vma.vm_start {
            mm.split_vma_below(i, addr)?;
            i += 1;
        }
        if addr + old_len < vma.vm_end {
            mm.split_vma(i, addr + old_len)?;
        }
        vma = mm.try_get(i)?.ok_or(-14)?;
    }
    copy_vma(mm, vma, addr, target, new_len, keep)?;
    if keep {
        dontunmap_complete(mm, addr, old_len)?;
    } else {
        unmap_source_vma(mm, addr, old_len);
    }
    Ok(())
}

/// Move a fixed, equal-length range one source segment at a time, preserving
/// the source gaps and per-VMA attributes as `remap_move()` does.
fn remap_move_fixed<S: VmaStore>(
    mm: &mut S,
    addr: u64,
    len: u64,
    new_addr: u64,
    dont_unmap: bool,
) -> Result<u64, i32> {
    let end = addr.wrapping_add(len);
    let mut segments: [RemapSegment; VMA_STORAGE_CAP] =
        core::array::from_fn(|_| RemapSegment::default());
    let mut count = 0usize;
    let mut last_end = addr;
    let mut seen = false;

    for i in 0..mm.map_count() {
        let Some(v) = mm.try_get(i)? else {
            continue;
        };
        if v.vm_end <= addr || v.vm_start >= end {
            continue;
        }
        let segment_start = v.vm_start.max(addr);
        let segment_end = v.vm_end.min(end);
        if segment_end <= segment_start {
            continue;
        }
        if !seen && segment_start != addr {
            return Err(-14);
        }
        if count >= VMA_STORAGE_CAP {
            return Err(-12);
        }
        let offset = if seen { v.vm_start - last_end } else { 0 };
        segments[count] = RemapSegment {
            source_start: segment_start,
            source_len: segment_end - segment_start,
            target_offset: offset,
        };
        count += 1;
        last_end = v.vm_end;
        seen = true;
        if segment_end >= end {
            break;
        }
    }
    if !seen {
        return Err(-14);
    }

    let mut target_addr = new_addr;
    let mut first_target = None;
    for segment in segments[..count].iter() {
        let target = target_addr.wrapping_add(segment.target_offset);
        // check_prep_vma precedes mremap_to for each individual segment.
        let source = remap_source(mm, segment.source_start)?;
        if dont_unmap && source.vm_flags & (VM_DONTEXPAND | VM_PFNMAP) != 0 {
            return Err(-22);
        }
        do_munmap(mm, target, segment.source_len)?;
        move_vma(
            mm,
            segment.source_start,
            segment.source_len,
            target,
            segment.source_len,
            dont_unmap,
        )?;
        if first_target.is_none() {
            first_target = Some(target);
        }
        target_addr = target + segment.source_len;
    }
    Ok(first_target.unwrap_or(new_addr))
}

/// `do_mremap()` (mm/mremap.c:2022): the
/// `check_mremap_params` gates, then shrink,
/// grow-in-place, or move (with `MREMAP_FIXED` /
/// `MREMAP_MAYMOVE`). `MREMAP_DONTUNMAP` leaves
/// the source mapping intact.
#[allow(clippy::too_many_arguments)] // the pinned do_mremap context
pub fn do_mremap<S: VmaStore>(
    mm: &mut S,
    addr: u64,
    old_len: u64,
    new_len: u64,
    flags: u32,
    new_addr: u64,
) -> Result<u64, i32> {
    let old_len = page_align(old_len);
    let new_len = page_align(new_len);
    if flags & !(MREMAP_MAYMOVE | MREMAP_FIXED | MREMAP_DONTUNMAP) != 0 {
        return Err(-22); // -EINVAL
    }
    if addr & (PAGE_SIZE - 1) != 0 {
        return Err(-22);
    }
    if new_len == 0 || new_len > mm.task_size() {
        return Err(-22);
    }
    let implies_new_addr = flags & (MREMAP_FIXED | MREMAP_DONTUNMAP) != 0;
    if implies_new_addr {
        if new_addr > mm.task_size().saturating_sub(new_len) || new_addr & (PAGE_SIZE - 1) != 0 {
            return Err(-22);
        }
        if flags & MREMAP_MAYMOVE == 0 {
            return Err(-22);
        }
        if flags & MREMAP_DONTUNMAP != 0 && old_len != new_len {
            return Err(-22);
        }
        // vrm_overlaps() uses the same wrapping unsigned-long arithmetic and
        // runs before the source VMA lookup.
        let end_old = addr.wrapping_add(old_len);
        let end_new = new_addr.wrapping_add(new_len);
        if end_old > new_addr && end_new > addr {
            return Err(-22);
        }
    }
    // Two potential unmap splits plus two slots for the move itself.
    // The early check reserves a third move slot for every DONTUNMAP.
    let required_headroom = 4 + usize::from(flags & MREMAP_DONTUNMAP != 0);
    if mm.map_count() > MAX_VMAS - required_headroom {
        return Err(-12);
    }
    if flags & MREMAP_FIXED != 0 && old_len == new_len {
        return remap_move_fixed(mm, addr, old_len, new_addr, flags & MREMAP_DONTUNMAP != 0);
    }
    let mut vma_idx = None;
    for i in 0..mm.map_count() {
        let Some(v) = mm.try_get(i)? else {
            continue;
        };
        if v.vm_start <= addr && addr < v.vm_end {
            vma_idx = Some(i);
            break;
        }
    }
    let vma_idx = vma_idx.ok_or(-14)?;
    let vma = mm.try_get(vma_idx)?.ok_or(-14)?;
    if old_len == 0 && vma.vm_flags & (VM_SHARED | VM_MAYSHARE) == 0 {
        return Err(-22);
    }
    let restricted = vma.vm_flags & (VM_DONTEXPAND | VM_PFNMAP) != 0;
    if flags & MREMAP_DONTUNMAP != 0 && restricted {
        return Err(-22);
    }
    // check_prep_vma() only performs the range bound when a new mapping or
    // an explicit-target remap will be needed. Shrinks and no-resize
    // requests without an implied target return before this check.
    if new_len > old_len || implies_new_addr {
        let check_old_len = if new_len < old_len { new_len } else { old_len };
        if check_old_len > vma.vm_end - addr {
            return Err(-14);
        }
    }
    if new_len > old_len {
        let pgoff = vma
            .vm_pgoff
            .wrapping_add((addr - vma.vm_start) >> PAGE_SHIFT);
        if pgoff.checked_add(new_len >> PAGE_SHIFT).is_none() {
            return Err(-22);
        }
        if restricted {
            return Err(-14);
        }
    }
    if new_len < old_len && !implies_new_addr {
        do_munmap(mm, addr.wrapping_add(new_len), old_len - new_len)?;
        return Ok(addr);
    }
    if new_len == old_len && !implies_new_addr {
        return Ok(addr);
    }
    // Grow in place when the following VMA leaves
    // room and no move was requested.
    if !implies_new_addr {
        let next = mm.try_get(vma_idx + 1)?;
        if let Some(end) = addr.checked_add(new_len).filter(|&end| {
            old_len == vma.vm_end - addr
                && end <= mm.task_size()
                && next.is_none_or(|right| end <= right.vm_start)
        }) {
            // expand_vma_in_place calls vma_merge_extend on the entire
            // source, even if the request starts in the middle. Charge only
            // the new gap, never the pages of an absorbed neighbor.
            let expanded = VmArea { vm_end: end, ..vma };
            if let Some(right) = next.filter(|&right| can_join(expanded, right)) {
                let joined = VmArea {
                    vm_end: right.vm_end,
                    vm_flags: vma_merged_flags(vma.vm_flags, right.vm_flags),
                    unfaulted_anon: vma.unfaulted_anon && right.unfaulted_anon,
                    ..vma
                };
                expand_neighbor(mm, vma_idx, vma, joined, vma_idx + 1, None)?;
            } else if !mm.set(vma_idx, expanded) {
                return Err(-12);
            }
            if vma.vm_flags & VM_LOCKED != 0 {
                mm.add_locked_vm(((new_len - old_len) >> PAGE_SHIFT) as i64);
            }
            return Ok(addr);
        }
        // `MREMAP_MAYMOVE` without a hint: fall
        // through to the move path below.
        if flags & MREMAP_MAYMOVE == 0 {
            return Err(-12); // -ENOMEM
        }
    }
    // Move: allocate the target (fixed or first-fit).  A MAYMOVE-only
    // hint is not an implied target; pinned vrm_set_new_addr() passes zero
    // to the area search in that case.
    let target_hint = if implies_new_addr { new_addr } else { 0 };
    let mut source_len = old_len;
    let target = if flags & MREMAP_FIXED != 0 {
        // mremap_to() unmaps a fixed destination before copying the source,
        // then revalidates the source because the unmap may invalidate VMAs.
        do_munmap(mm, new_addr, new_len)?;
        // shrink_vma drops the tail before the copy. It can cross VMA
        // boundaries and invalidate the source, just like target removal.
        if new_len < old_len {
            remap_source(mm, addr)?;
            do_munmap(mm, addr + new_len, old_len - new_len)?;
            source_len = new_len;
        }
        new_addr
    } else {
        match get_unmapped_area(mm, target_hint, new_len) {
            Some(a) => a,
            None => return Err(-12),
        }
    };
    move_vma(
        mm,
        addr,
        source_len,
        target,
        new_len,
        flags & MREMAP_DONTUNMAP != 0,
    )?;
    Ok(target)
}

/// `MADV_*` (uapi/asm-generic/mman-common.h).
pub const MADV_NORMAL: i32 = 0;
pub const MADV_RANDOM: i32 = 1;
pub const MADV_SEQUENTIAL: i32 = 2;
pub const MADV_WILLNEED: i32 = 3;
pub const MADV_DONTNEED: i32 = 4;
pub const MADV_FREE: i32 = 8;
pub const MADV_REMOVE: i32 = 9;
pub const MADV_DONTFORK: i32 = 10;
pub const MADV_DOFORK: i32 = 11;
pub const MADV_DONTDUMP: i32 = 16;
pub const MADV_DODUMP: i32 = 17;
pub const MADV_WIPEONFORK: i32 = 18;
pub const MADV_KEEPONFORK: i32 = 19;
pub const MADV_COLD: i32 = 20;
pub const MADV_PAGEOUT: i32 = 21;
pub const MADV_POPULATE_READ: i32 = 22;
pub const MADV_POPULATE_WRITE: i32 = 23;
pub const MADV_DONTNEED_LOCKED: i32 = 24;

/// `madvise_behavior_valid()` (mm/madvise.c)
/// for the pinned config (`CONFIG_KSM` and
/// `CONFIG_TRANSPARENT_HUGEPAGE` unset, no
/// memory-failure): KSM / THP / collapse /
/// guard / poison behaviors are invalid.
fn madvise_behavior_valid(behavior: i32) -> bool {
    matches!(
        behavior,
        MADV_NORMAL
            | MADV_RANDOM
            | MADV_SEQUENTIAL
            | MADV_WILLNEED
            | MADV_DONTNEED
            | MADV_FREE
            | MADV_REMOVE
            | MADV_DONTFORK
            | MADV_DOFORK
            | MADV_DONTDUMP
            | MADV_DODUMP
            | MADV_WIPEONFORK
            | MADV_KEEPONFORK
            | MADV_COLD
            | MADV_PAGEOUT
            | MADV_POPULATE_READ
            | MADV_POPULATE_WRITE
            | MADV_DONTNEED_LOCKED
    )
}

/// `do_madvise()` (mm/madvise.c:2007): behavior
/// validity and `check_input_range` gates, then
/// the `madvise_walk_vmas` coverage walk — a
/// gap inside the range yields `-ENOMEM` (after
/// applying the behavior to the VMAs found), as
/// upstream does. Flag behaviors rewrite
/// `vm_flags` per VMA. File hole punches require
/// [`do_madvise_with_files`]. Other page-level behaviors
/// (`WILLNEED` / `DONTNEED` / `FREE` / `COLD` /
/// `PAGEOUT` / `POPULATE_*`) have no VMA-level
/// effect in this model.
pub fn do_madvise<S: VmaStore>(
    mm: &mut S,
    start: u64,
    len_in: u64,
    behavior: i32,
) -> Result<(), i32> {
    do_madvise_with_files(mm, start, len_in, behavior, None)
}

/// VFS context for file-backed MADV_REMOVE. Resolve the nonzero vm_file
/// identity to a live FileTable slot (which can itself be zero). The file
/// operation receives that slot, mode, byte offset and byte count.
pub struct MadviseFiles<'a> {
    pub registry: &'a fs_core::superblock::FileSystemRegistry,
    pub dentries: &'a fs_core::dentry::DentryTable,
    pub inodes: &'a fs_core::inode::InodeTable,
    pub files: &'a mut fs_core::open::FileTable,
    pub resolve: &'a dyn Fn(usize) -> Option<usize>,
    pub fallocate: &'a mut dyn FnMut(usize, u32, i64, i64) -> i32,
}

/// mm/madvise.c:madvise_remove. The VMA survives both success and
/// failure. Only the covered file bytes are passed to the filesystem.
fn madvise_remove(
    v: VmArea,
    start: u64,
    end: u64,
    files: Option<&mut MadviseFiles<'_>>,
) -> Result<(), i32> {
    use fs_core::fallocate::{vfs_fallocate, FALLOC_FL_KEEP_SIZE, FALLOC_FL_PUNCH_HOLE};
    if v.vm_flags & VM_LOCKED != 0 || v.vm_file == 0 {
        return Err(-22);
    }
    let shared_write = VM_SHARED | VM_MAYWRITE;
    let Some(ctx) = files else {
        // Metadata-only callers have no filesystem to perform a punch.
        return Err(if v.vm_flags & shared_write == shared_write {
            -95
        } else {
            -13
        });
    };
    let slot = (ctx.resolve)(v.vm_file).ok_or(-22)?;
    let file = ctx.files.get(slot).ok_or(-22)?;
    let dentry = ctx.dentries.get(file.f_path.dentry).ok_or(-22)?;
    if ctx.inodes.get(dentry.d_inode).is_none() || file.count == 0 {
        return Err(-22);
    }
    if v.vm_flags & shared_write != shared_write {
        return Err(-13);
    }
    let offset = (v.vm_pgoff << PAGE_SHIFT).wrapping_add(start - v.vm_start) as i64;
    // The table is exclusively borrowed across the call, so this extra
    // reference cannot disappear while the file operation runs.
    if file.count == u32::MAX || !ctx.files.fget(slot) {
        return Err(-75);
    }
    struct FileRef<'a>(&'a mut fs_core::open::FileTable, usize);
    impl Drop for FileRef<'_> {
        fn drop(&mut self) {
            assert!(self.0.fput(self.1), "lost MADV_REMOVE file reference");
        }
    }
    let held = FileRef(ctx.files, slot);
    let mut punch = |mode, off, len| (ctx.fallocate)(slot, mode, off, len);
    let result = vfs_fallocate(
        ctx.registry,
        ctx.dentries,
        ctx.inodes,
        held.0,
        slot,
        FALLOC_FL_PUNCH_HOLE | FALLOC_FL_KEEP_SIZE,
        offset,
        (end - start) as i64,
        Some(&mut punch),
    );
    if result == 0 {
        Ok(())
    } else {
        Err(result)
    }
}

/// Run the advice walk with optional VFS state for file operations.
pub fn do_madvise_with_files<S: VmaStore>(
    mm: &mut S,
    start: u64,
    len_in: u64,
    behavior: i32,
    mut files: Option<&mut MadviseFiles<'_>>,
) -> Result<(), i32> {
    if !madvise_behavior_valid(behavior) {
        return Err(-22); // -EINVAL
    }
    if start & (PAGE_SIZE - 1) != 0 {
        return Err(-22);
    }
    let len = page_align(len_in);
    if len_in != 0 && len == 0 {
        return Err(-22);
    }
    if start.checked_add(len).is_none() {
        return Err(-22);
    }
    if len_in == 0 {
        return Ok(());
    }
    let end = start + len;
    // Validate every record before the coverage walk or any flag update.  A
    // backing read failure must not result in a partial madvise transition.
    for i in 0..mm.map_count() {
        mm.try_get(i)?;
    }
    // Splits and merges change the next slot. Resume at the surviving
    // mapping's end, remembering holes without abandoning later mappings.
    let mut i = 0;
    let mut cursor = start;
    let mut gap = false;
    while cursor < end && i < mm.map_count() {
        let v = mm.try_get(i)?.ok_or(-12)?;
        if v.vm_end <= cursor {
            i += 1;
            continue;
        }
        if v.vm_start >= end {
            break;
        }
        if v.vm_start > cursor {
            gap = true;
            cursor = v.vm_start;
        }
        let mut flags = v.vm_flags;
        match behavior {
            MADV_REMOVE => {
                let next = v.vm_end.min(end);
                madvise_remove(v, cursor, next, files.as_deref_mut())?;
                cursor = next;
                i += 1;
                continue;
            }
            MADV_NORMAL => flags &= !(VM_SEQ_READ | VM_RAND_READ),
            MADV_SEQUENTIAL => flags = (flags & !VM_RAND_READ) | VM_SEQ_READ,
            MADV_RANDOM => flags = (flags & !VM_SEQ_READ) | VM_RAND_READ,
            MADV_DONTFORK => flags |= VM_DONTCOPY,
            MADV_DOFORK => {
                if flags & VM_SPECIAL != 0 {
                    return Err(-22);
                }
                flags &= !VM_DONTCOPY;
            }
            MADV_WIPEONFORK => {
                if v.vm_file != 0 || flags & VM_SHARED != 0 {
                    return Err(-22);
                }
                flags |= VM_WIPEONFORK;
            }
            MADV_KEEPONFORK => flags &= !VM_WIPEONFORK,
            MADV_DONTDUMP => flags |= VM_DONTDUMP,
            MADV_DODUMP => {
                if flags & VM_SPECIAL != 0 {
                    return Err(-22);
                }
                flags &= !VM_DONTDUMP;
            }
            // Page-level behaviors: no VMA state.
            _ => {}
        }
        let (slot, next) = vma_modify_flags(mm, i, v, cursor, v.vm_end.min(end), flags, -11)?;
        cursor = next;
        i = slot + 1;
    }
    if gap || cursor < end {
        return Err(-12); // -ENOMEM
    }
    Ok(())
}

/// `FMODE_READ` / `FMODE_WRITE` (include/linux/fs.h).
pub const FMODE_READ: u32 = 1 << 0;
pub const FMODE_WRITE: u32 = 1 << 1;

/// Backing-file state for the `mmap_region` file
/// legs (mm/mmap.c): access mode, append/swap
/// markers, `path_noexec`, `can_mmap_file`, and
/// the `memfd_check_seals_mmap` result (0 = ok,
/// else the errno to return).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileMap {
    pub f_mode: u32,
    pub is_append: bool,
    pub is_swapfile: bool,
    pub noexec: bool,
    pub can_mmap: bool,
    pub seals_err: i32,
}

/// `stack_guard_gap` default (mm/mmap.c:955).
pub const STACK_GUARD_GAP: u64 = 256 << PAGE_SHIFT;

/// `brk()` syscall (mm/mmap.c): shrink by
/// unmapping `[newbrk, oldbrk)`; grow by
/// extending the VMA ending at `oldbrk` or
/// creating a new anonymous data VMA
/// (`do_brk_flags`). Failures return the
/// previous `brk` unchanged. No heap is set
/// up when `mm.brk == 0`, so growth starts
/// from `mm.start_brk`.
pub fn do_brk<S: VmaStore>(mm: &mut S, brk: u64, max_map_count: usize) -> u64 {
    let orig_brk = mm.brk();
    // The model has start_brk but no CONFIG_COMPAT_BRK end_data override.
    if brk < mm.start_brk() || brk > mm.task_size() {
        return orig_brk;
    }
    let newbrk = page_align(brk);
    let oldbrk = page_align(orig_brk);
    if oldbrk == newbrk {
        mm.set_brk(brk);
        return brk;
    }
    // Validate all backing records before modifying any mapping.
    for i in 0..mm.map_count() {
        if mm.try_get(i).is_err() {
            return orig_brk;
        }
    }
    if brk <= orig_brk {
        // vma_find accepts a leading hole but stops before oldbrk.
        match mm.try_find_vma(newbrk) {
            Ok(Some(v)) if v.vm_start < oldbrk => {}
            _ => return orig_brk,
        }
        // Publish before unmap, restoring the raw break on failure.
        mm.set_brk(brk);
        if do_munmap(mm, newbrk, oldbrk - newbrk).is_err() {
            mm.set_brk(orig_brk);
            return orig_brk;
        }
        return brk;
    }
    let base = if orig_brk == 0 {
        page_align(mm.start_brk())
    } else {
        oldbrk
    };
    if newbrk <= base || newbrk > mm.task_size() {
        return orig_brk;
    }
    // The first VMA ending after base also covers overlaps. vm_start_gap
    // reserves extra space only for downward stacks among modeled flags.
    match mm.try_find_vma(base) {
        Ok(Some(next)) => {
            let gap = if next.vm_flags & VM_GROWSDOWN != 0 {
                STACK_GUARD_GAP
            } else {
                0
            };
            if newbrk.saturating_add(PAGE_SIZE) > next.vm_start.saturating_sub(gap) {
                return orig_brk;
            }
        }
        Ok(None) => {}
        Err(_) => return orig_brk,
    }
    if mm.map_count() > max_map_count {
        return orig_brk;
    }
    let data_flags = VM_READ | VM_WRITE | VM_MAYREAD | VM_MAYWRITE | VM_MAYEXEC;
    // Extend only when the pinned merge attributes match.  Otherwise
    // do_brk_flags allocates a new anonymous VMA instead of changing the old one.
    let mut extend = None;
    for i in 0..mm.map_count() {
        match mm.try_get(i) {
            Ok(Some(v)) if v.vm_end == base => {
                let pages = (v.vm_end - v.vm_start) >> PAGE_SHIFT;
                if vma_flags_mergeable(v.vm_flags, data_flags)
                    && v.vm_file == 0
                    && v.vm_pgoff.wrapping_add(pages) == base >> PAGE_SHIFT
                {
                    extend = Some((i, v));
                }
                break;
            }
            Ok(_) => {}
            Err(_) => return orig_brk,
        }
    }
    if let Some((i, current)) = extend {
        if !mm.set(
            i,
            VmArea {
                vm_end: newbrk,
                vm_flags: vma_merged_flags(current.vm_flags, data_flags),
                ..current
            },
        ) {
            return orig_brk;
        }
        mm.set_brk(brk);
        return brk;
    }
    let mut heap = mapping(base, newbrk, data_flags, base >> PAGE_SHIFT, 0);
    heap.unfaulted_anon = true;
    if install_mapping(mm, heap, None).is_err() {
        return orig_brk;
    }
    mm.set_brk(brk);
    brk
}

/// `do_mlock()` (mm/mlock.c:619): align the range
/// down/up, gate on `can_do_mlock` and the
/// `RLIMIT_MEMLOCK` accounting (already-locked
/// pages in the range are not double-counted),
/// then split at the boundaries and set/clear
/// `VM_LOCKED`, tracking `locked_vm`. Special
/// VMAs (`VM_SPECIAL`) are skipped, as upstream
/// `vma_supports_mlock` does. `munlock` is the
/// same walk with `lock == false`.
#[allow(clippy::too_many_arguments)] // the pinned do_mlock context
pub fn do_mlock<S: VmaStore>(
    mm: &mut S,
    start: u64,
    len: u64,
    lock: bool,
    memlock_limit_pages: u64,
    cap_ipc_lock: bool,
    can_do_mlock: bool,
) -> Result<(), i32> {
    if lock && !can_do_mlock {
        return Err(-1); // -EPERM
    }
    let off = start & (PAGE_SIZE - 1);
    let len = page_align(len.wrapping_add(off));
    let start = start & !(PAGE_SIZE - 1);
    // do_mlock checks the limit before apply_vma_lock_flags validates
    // the end. munlock enters apply_vma_lock_flags directly.
    if lock && !cap_ipc_lock {
        let locked = (len >> PAGE_SHIFT).wrapping_add(mm.locked_vm());
        if locked > memlock_limit_pages {
            // count_mm_mlocked_page_nr clamps only this coverage walk.
            let limit = start.saturating_add(len);
            let mut already = 0;
            mm.try_for_each_vma(&mut |v| {
                if v.vm_flags & VM_LOCKED != 0 && v.vm_start < limit && start < v.vm_end {
                    already += v.vm_end.min(limit) - v.vm_start.max(start);
                }
            })?;
            if locked.wrapping_sub(already >> PAGE_SHIFT) > memlock_limit_pages {
                return Err(-12);
            }
        }
    }
    let end = start.checked_add(len).ok_or(-22)?;
    if len == 0 {
        return Ok(());
    }
    // A backing read failure must not leave partial lock state behind.
    for i in 0..mm.map_count() {
        mm.try_get(i)?;
    }
    let mut i = 0;
    let mut cursor = start;
    while cursor < end {
        let v = mm.try_get(i)?.ok_or(-12)?;
        if v.vm_end <= cursor {
            i += 1;
            continue;
        }
        if v.vm_start > cursor {
            return Err(-12);
        }
        if v.vm_flags & (VM_SPECIAL | VM_HUGETLB) != 0 {
            cursor = v.vm_end;
            i += 1;
            continue;
        }
        let stop = v.vm_end.min(end);
        let flags = (v.vm_flags & !(VM_LOCKED | VM_LOCKONFAULT)) | if lock { VM_LOCKED } else { 0 };
        let (slot, next) = vma_modify_flags(mm, i, v, cursor, stop, flags, -12)?;
        if lock != (v.vm_flags & VM_LOCKED != 0) {
            let pages = ((stop - cursor) >> PAGE_SHIFT) as i64;
            mm.add_locked_vm(if lock { pages } else { -pages });
        }
        cursor = next;
        i = slot + 1;
    }
    Ok(())
}

/// `do_munlock()` (mm/mlock.c): unlock the range.
#[allow(clippy::too_many_arguments)] // the pinned do_mlock context
pub fn do_munlock<S: VmaStore>(
    mm: &mut S,
    start: u64,
    len: u64,
    memlock_limit_pages: u64,
    cap_ipc_lock: bool,
    can_do_mlock: bool,
) -> Result<(), i32> {
    do_mlock(
        mm,
        start,
        len,
        false,
        memlock_limit_pages,
        cap_ipc_lock,
        can_do_mlock,
    )
}

/// `remap_file_pages()` (mm/mmap.c:1101): the
/// deprecated emulation. `prot` must be 0;
/// the target must be a shared file VMA
/// (contiguous same-file/same-flags VMAs may
/// extend the range); the range is then
/// re-mapped at `pgoff` with
/// `MAP_SHARED | MAP_FIXED | MAP_POPULATE`
/// (plus `MAP_LOCKED` when the source was
/// locked) via `do_mmap_file`.
pub fn remap_file_pages<S: VmaStore>(
    mm: &mut S,
    start: u64,
    size: u64,
    prot: u32,
    pgoff: u64,
    flags: u32,
    max_map_count: usize,
) -> Result<(), i32> {
    if prot != 0 {
        return Err(-22); // -EINVAL
    }
    let start = start & !(PAGE_SIZE - 1);
    let size = size & !(PAGE_SIZE - 1);
    if start.checked_add(size).is_none() || start + size <= start {
        return Err(-22);
    }
    if pgoff.checked_add(size >> PAGE_SHIFT).is_none() {
        return Err(-22);
    }
    let mut found: Option<VmArea> = None;
    if mm
        .try_for_each_vma(&mut |v| {
            if found.is_none() && v.vm_start <= start && start < v.vm_end {
                found = Some(*v);
            }
        })
        .is_err()
    {
        return Err(-12);
    }
    let Some(vma) = found else {
        return Err(-22);
    };
    if vma.vm_flags & VM_SHARED == 0 || vma.vm_file == 0 {
        return Err(-22);
    }
    // Multi-VMA range: every VMA up to `end`
    // must be contiguous, same file, same flags.
    let end = start + size;
    let mut cursor = vma;
    while cursor.vm_end < end {
        let mut next: Option<VmArea> = None;
        if mm
            .try_for_each_vma(&mut |v| {
                if next.is_none() && v.vm_start == cursor.vm_end {
                    next = Some(*v);
                }
            })
            .is_err()
        {
            return Err(-12);
        }
        let Some(next) = next else {
            return Err(-22);
        };
        if next.vm_file != vma.vm_file || next.vm_flags != vma.vm_flags {
            return Err(-22);
        }
        cursor = next;
    }
    let mut new_prot = 0;
    if vma.vm_flags & VM_READ != 0 {
        new_prot |= PROT_READ;
    }
    if vma.vm_flags & VM_WRITE != 0 {
        new_prot |= PROT_WRITE;
    }
    if vma.vm_flags & VM_EXEC != 0 {
        new_prot |= PROT_EXEC;
    }
    let mut new_flags = flags & MAP_NONBLOCK;
    new_flags |= MAP_SHARED | MAP_FIXED | MAP_POPULATE;
    if vma.vm_flags & VM_LOCKED != 0 {
        new_flags |= MAP_LOCKED;
    }
    let file_state = FileMap {
        f_mode: FMODE_READ | FMODE_WRITE,
        can_mmap: true,
        ..Default::default()
    };
    do_mmap_file(
        mm,
        vma.vm_file,
        start,
        size,
        new_prot,
        new_flags,
        pgoff,
        max_map_count,
        false,
        &file_state,
    )
    .map(|_| ())
}

/// `vm_mmap_pgoff()` (mm/util.c:565): the
/// locking / security / fsnotify seams are
/// 0 in this model; dispatch to `do_mmap`
/// (anonymous) or `do_mmap_file`.
#[allow(clippy::too_many_arguments)] // the pinned vm_mmap_pgoff context
pub fn vm_mmap_pgoff<S: VmaStore>(
    mm: &mut S,
    file: Option<(usize, &FileMap)>,
    addr: u64,
    len: u64,
    prot: u32,
    flags: u32,
    pgoff: u64,
    max_map_count: usize,
    read_implies_exec: bool,
) -> Result<u64, i32> {
    match file {
        Some((handle, fm)) => do_mmap_file(
            mm,
            handle,
            addr,
            len,
            prot,
            flags,
            pgoff,
            max_map_count,
            read_implies_exec,
            fm,
        ),
        None => do_mmap(
            mm,
            0,
            addr,
            len,
            prot,
            flags,
            pgoff,
            max_map_count,
            read_implies_exec,
        ),
    }
}

/// `vm_mmap()` (mm/util.c:608): byte-offset
/// form. Offset overflow against
/// `PAGE_ALIGN(len)` and a non-page-aligned
/// offset are `-EINVAL`; the pgoff is
/// `offset >> PAGE_SHIFT`.
#[allow(clippy::too_many_arguments)] // the pinned vm_mmap context
pub fn vm_mmap<S: VmaStore>(
    mm: &mut S,
    file: Option<(usize, &FileMap)>,
    addr: u64,
    len: u64,
    prot: u32,
    flags: u32,
    offset: u64,
    max_map_count: usize,
    read_implies_exec: bool,
) -> Result<u64, i32> {
    if offset.checked_add(page_align(len)).is_none() || offset & (PAGE_SIZE - 1) != 0 {
        return Err(-22); // -EINVAL
    }
    vm_mmap_pgoff(
        mm,
        file,
        addr,
        len,
        prot,
        flags,
        offset >> PAGE_SHIFT,
        max_map_count,
        read_implies_exec,
    )
}

/// `do_mmap()` (mm/mmap.c:338) validation legs:
/// `len == 0` → `-EINVAL`, `PAGE_ALIGN` overflow
/// → `-ENOMEM`, `pgoff` overflow → `-EOVERFLOW`,
/// `map_count` over the sysctl limit → `-ENOMEM`,
/// then address selection and region insertion.
/// `personality_read_implies_exec` models
/// `READ_IMPLIES_EXEC` except on noexec mounts.
/// `file_state`
/// runs the `mmap_region` file legs when mapping
/// a backing file.
#[allow(clippy::too_many_arguments)] // the pinned do_mmap context
fn do_mmap_inner<S: VmaStore>(
    mm: &mut S,
    file: usize,
    addr: u64,
    len: u64,
    prot: u32,
    flags: u32,
    pgoff: u64,
    max_map_count: usize,
    read_implies_exec: bool,
    file_state: Option<&FileMap>,
) -> Result<u64, i32> {
    if len == 0 {
        return Err(-22); // -EINVAL
    }
    let mut prot = prot;
    if prot & PROT_READ != 0 && read_implies_exec && !file_state.is_some_and(|fm| fm.noexec) {
        prot |= PROT_EXEC;
    }
    let mut flags = flags;
    let noreplace = flags & MAP_FIXED_NOREPLACE != 0;
    if noreplace {
        flags |= MAP_FIXED;
    }
    let len = page_align(len);
    if len == 0 {
        return Err(-12);
    }
    if pgoff.checked_add(len >> PAGE_SHIFT).is_none() {
        return Err(-75); // -EOVERFLOW
    }
    if mm.map_count() > max_map_count {
        return Err(-12);
    }
    let start = if flags & MAP_FIXED != 0 {
        addr
    } else if flags & MAP_32BIT != 0 {
        match get_unmapped_area_32bit(mm, len) {
            Some(a) => a,
            None => return Err(-12),
        }
    } else {
        let mut a = match get_unmapped_area(mm, addr, len) {
            Some(a) => a,
            None => return Err(-12),
        };
        // `MAP_ABOVE4G`: the search low limit is
        // 4 GiB; retry from there if the first
        // fit landed below it, and never return
        // an address below the limit.
        if flags & MAP_ABOVE4G != 0 && a < SZ_4G {
            a = match get_unmapped_area(mm, SZ_4G, len) {
                Some(a) => a,
                None => return Err(-12),
            };
            if a < SZ_4G {
                return Err(-12);
            }
        }
        a
    };
    let end = start.checked_add(len).ok_or(-12)?;
    if end > mm.task_size() {
        return Err(-12);
    }
    if start & (PAGE_SIZE - 1) != 0 {
        return Err(-22);
    }
    if noreplace && mm.try_find_vma_intersection(start, end)?.is_some() {
        return Err(-17);
    }
    let mut vm_flags = vm_flags_from(prot, flags);
    let mut pgoff = pgoff;
    if let Some(fm) = file_state {
        match flags & MAP_TYPE {
            MAP_SHARED => {
                if prot & PROT_WRITE != 0 {
                    if fm.f_mode & FMODE_WRITE == 0 {
                        return Err(-13);
                    }
                    if fm.is_swapfile {
                        return Err(-26);
                    }
                }
                if fm.is_append && fm.f_mode & FMODE_WRITE != 0 {
                    return Err(-13);
                }
                if fm.f_mode & FMODE_WRITE == 0 {
                    vm_flags &= !(VM_MAYWRITE | VM_SHARED);
                }
            }
            MAP_PRIVATE => {}
            _ => return Err(-22),
        }
        // Shared mappings fall through to the private file gates.
        if fm.f_mode & FMODE_READ == 0 {
            return Err(-13);
        }
        if fm.noexec {
            if vm_flags & VM_EXEC != 0 {
                return Err(-1);
            }
            vm_flags &= !VM_MAYEXEC;
        }
        if !fm.can_mmap {
            return Err(-19);
        }
        if vm_flags & VM_GROWSDOWN != 0 {
            return Err(-22);
        }
        if fm.seals_err != 0 {
            return Err(fm.seals_err);
        }
    } else {
        match flags & MAP_TYPE {
            MAP_SHARED if vm_flags & VM_GROWSDOWN == 0 => pgoff = 0,
            MAP_PRIVATE => pgoff = start >> PAGE_SHIFT,
            _ => return Err(-22),
        }
    }
    // do_mmap validates the request before mmap_region may detach any
    // existing mappings. NOREPLACE already established an empty range.
    let mut vma = mapping(start, end, vm_flags, pgoff, file);
    vma.unfaulted_anon = file_state.is_none() && file == 0 && flags & MAP_TYPE == MAP_PRIVATE;
    if flags & MAP_FIXED != 0 && !noreplace && mm.try_find_vma_intersection(start, end)?.is_some() {
        if vma.vm_flags & VM_SPECIAL != 0 {
            vma.vm_flags &= !VM_LOCKED;
        }
        clear_range(mm, start, len, Some(vma))?;
        return Ok(start);
    }
    install_mapping(mm, vma, None)
}

/// Anonymous `do_mmap()` (see `do_mmap_inner`).
#[allow(clippy::too_many_arguments)] // the pinned do_mmap context
pub fn do_mmap<S: VmaStore>(
    mm: &mut S,
    file: usize,
    addr: u64,
    len: u64,
    prot: u32,
    flags: u32,
    pgoff: u64,
    max_map_count: usize,
    read_implies_exec: bool,
) -> Result<u64, i32> {
    do_mmap_inner(
        mm,
        file,
        addr,
        len,
        prot,
        flags,
        pgoff,
        max_map_count,
        read_implies_exec,
        None,
    )
}

/// `do_mmap()` mapping a backing file, running
/// the `mmap_region` file legs.
#[allow(clippy::too_many_arguments)] // the pinned do_mmap context
pub fn do_mmap_file<S: VmaStore>(
    mm: &mut S,
    file: usize,
    addr: u64,
    len: u64,
    prot: u32,
    flags: u32,
    pgoff: u64,
    max_map_count: usize,
    read_implies_exec: bool,
    file_state: &FileMap,
) -> Result<u64, i32> {
    do_mmap_inner(
        mm,
        file,
        addr,
        len,
        prot,
        flags,
        pgoff,
        max_map_count,
        read_implies_exec,
        Some(file_state),
    )
}
