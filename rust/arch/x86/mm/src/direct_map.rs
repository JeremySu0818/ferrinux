// SPDX-License-Identifier: GPL-2.0-only
//! Early x86-64 direct-map construction.
//!
//! This is the four-level (LA57-off) counterpart of
//! `arch/x86/mm/init.c` and `init_64.c`: range splitting, the
//! `pfn_mapped` interval set, and population of a kernel physical mapping.
//! Allocation policy stays with the caller through [`EarlyPageTableMemory`].
//! The trait returns zeroed, page-aligned frames and performs all physical
//! memory access behind that contract; the builder itself contains no raw
//! pointer dereference.

use super::init::MapError;
pub use super::{PMD_SHIFT, PMD_SIZE};
use super::{PTE_NX, PTE_PRESENT, PTE_PS, PTE_RW, PTE_USER};

pub const PAGE_SHIFT: u32 = 12;
pub const PAGE_SIZE: u64 = 1 << PAGE_SHIFT;
pub const PUD_SHIFT: u32 = 30;
pub const PUD_SIZE: u64 = 1 << PUD_SHIFT;
pub const PGDIR_SHIFT: u32 = 39;
pub const PGDIR_SIZE: u64 = 1 << PGDIR_SHIFT;
pub const PTRS_PER_TABLE: usize = 512;
pub const PAGE_OFFSET_BASE_L4: u64 = 0xffff_8880_0000_0000;
pub const ISA_END_ADDRESS: u64 = 0x10_0000;

pub const PG_LEVEL_4K: u32 = 0;
pub const PG_LEVEL_2M: u32 = 1;
pub const PG_LEVEL_1G: u32 = 2;
pub const PAGE_SIZE_2M: u32 = 1 << PG_LEVEL_2M;
pub const PAGE_SIZE_1G: u32 = 1 << PG_LEVEL_1G;

pub const PTE_ACCESSED: u64 = 1 << 5;
pub const PTE_DIRTY: u64 = 1 << 6;
pub const PTE_GLOBAL: u64 = 1 << 8;
/// `_PAGE_TABLE`: present, writable, user, accessed and dirty.  The
/// four-level populate helpers use this for non-leaf entries.
pub const TABLE_FLAGS: u64 = PTE_PRESENT | PTE_RW | PTE_USER | PTE_ACCESSED | PTE_DIRTY;
/// `PAGE_KERNEL`: present, writable, accessed, dirty, global and NX.
pub const PAGE_KERNEL: u64 = PTE_PRESENT | PTE_RW | PTE_ACCESSED | PTE_DIRTY | PTE_GLOBAL | PTE_NX;
/// `PAGE_KERNEL_LARGE`: `PAGE_KERNEL` plus the large-page bit.
pub const PAGE_KERNEL_LARGE: u64 = PAGE_KERNEL | PTE_PS;

const PTE_PAT_LARGE: u64 = 1 << 12;

/// `protval_4k_2_large` (`arch/x86/include/asm/pgtable_types.h:496-500`):
/// move the 4 KiB PAT bit (bit 7) to the large-page PAT bit (bit 12).
#[inline]
const fn protval_4k_2_large(val: u64) -> u64 {
    (val & !(PTE_PS | PTE_PAT_LARGE)) | ((val & PTE_PS) << (12 - 7))
}

/// `protval_large_2_4k` (`arch/x86/include/asm/pgtable_types.h:505-510`):
/// move the large-page PAT bit (bit 12) to the 4 KiB PAT bit (bit 7).
#[inline]
const fn protval_large_2_4k(val: u64) -> u64 {
    (val & !(PTE_PS | PTE_PAT_LARGE)) | ((val & PTE_PAT_LARGE) >> (12 - 7))
}

pub const ADDR_MASK: u64 = 0x000f_ffff_ffff_f000;
pub const PFN_MAPPED_CAP: usize = 320;

#[inline]
const fn index(address: u64, shift: u32) -> usize {
    ((address >> shift) & (PTRS_PER_TABLE as u64 - 1)) as usize
}

#[inline]
const fn round_down(value: u64, alignment: u64) -> u64 {
    value & !(alignment - 1)
}

#[inline]
const fn round_up(value: u64, alignment: u64) -> u64 {
    value.wrapping_add(alignment - 1) & !(alignment - 1)
}

/// C's `(address & MASK) + SIZE` next-boundary operation.  Unlike
/// `round_up`, this always advances when `address` is already aligned.
#[inline]
const fn next_boundary(value: u64, alignment: u64) -> u64 {
    (value & !(alignment - 1)).wrapping_add(alignment)
}

#[inline]
const fn pfn_down(value: u64) -> u64 {
    value >> PAGE_SHIFT
}

/// One `struct map_range` from `init.c`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapRange {
    pub start: u64,
    pub end: u64,
    pub page_size_mask: u32,
}

impl MapRange {
    pub const fn new(start: u64, end: u64, page_size_mask: u32) -> Self {
        Self {
            start,
            end,
            page_size_mask,
        }
    }
}

pub const NR_RANGE_MR: usize = 5;

pub struct RangeSplit {
    ranges: [MapRange; NR_RANGE_MR],
    len: usize,
}

impl RangeSplit {
    pub const fn new() -> Self {
        Self {
            ranges: [MapRange::new(0, 0, 0); NR_RANGE_MR],
            len: 0,
        }
    }

    pub fn as_slice(&self) -> &[MapRange] {
        &self.ranges[..self.len]
    }

    fn save(&mut self, start: u64, end: u64, page_size_mask: u32) -> Result<(), MapError> {
        if start >= end {
            return Ok(());
        }
        if self.len >= NR_RANGE_MR {
            return Err(MapError::Invalid);
        }
        self.ranges[self.len] = MapRange::new(start, end, page_size_mask);
        self.len += 1;
        Ok(())
    }
}

impl Default for RangeSplit {
    fn default() -> Self {
        Self::new()
    }
}

/// `split_mem_range` (init.c:401-499), including the early-boot page-size
/// upgrades and the adjacent-range merge.  `is_memory(base, size)` is the
/// pinned `memblock_is_region_memory` subset predicate.
pub fn split_mem_range(
    start: u64,
    end: u64,
    page_size_mask: u32,
    after_bootmem: bool,
    is_memory: impl Fn(u64, u64) -> bool,
) -> Result<RangeSplit, MapError> {
    let mut mr = RangeSplit::new();
    let limit_pfn = pfn_down(end);
    let mut pfn = pfn_down(start);
    let start_pfn = pfn;

    // x86-64 head: not PMD aligned.
    let mut end_pfn = round_up(pfn, 1u64 << (PMD_SHIFT - PAGE_SHIFT));
    if end_pfn > limit_pfn {
        end_pfn = limit_pfn;
    }
    if start_pfn < end_pfn {
        mr.save(start_pfn << PAGE_SHIFT, end_pfn << PAGE_SHIFT, 0)?;
        pfn = end_pfn;
    }

    // 2 MiB range.  The x86-64 end is rounded up to a PUD and then capped
    // at the PMD-aligned limit, exactly as in the pin.
    let start_pfn = round_up(pfn, 1u64 << (PMD_SHIFT - PAGE_SHIFT));
    let mut end_pfn = round_up(pfn, 1u64 << (PUD_SHIFT - PAGE_SHIFT));
    let pmd_limit = round_down(limit_pfn, 1u64 << (PMD_SHIFT - PAGE_SHIFT));
    if end_pfn > pmd_limit {
        end_pfn = pmd_limit;
    }
    if start_pfn < end_pfn {
        mr.save(
            start_pfn << PAGE_SHIFT,
            end_pfn << PAGE_SHIFT,
            page_size_mask & PAGE_SIZE_2M,
        )?;
        pfn = end_pfn;
    }

    // 1 GiB range.
    let start_pfn = round_up(pfn, 1u64 << (PUD_SHIFT - PAGE_SHIFT));
    let end_pfn = round_down(limit_pfn, 1u64 << (PUD_SHIFT - PAGE_SHIFT));
    if start_pfn < end_pfn {
        mr.save(
            start_pfn << PAGE_SHIFT,
            end_pfn << PAGE_SHIFT,
            page_size_mask & (PAGE_SIZE_2M | PAGE_SIZE_1G),
        )?;
        pfn = end_pfn;
    }

    // Tail not 1 GiB aligned.
    let start_pfn = round_up(pfn, 1u64 << (PMD_SHIFT - PAGE_SHIFT));
    let end_pfn = round_down(limit_pfn, 1u64 << (PMD_SHIFT - PAGE_SHIFT));
    if start_pfn < end_pfn {
        mr.save(
            start_pfn << PAGE_SHIFT,
            end_pfn << PAGE_SHIFT,
            page_size_mask & PAGE_SIZE_2M,
        )?;
        pfn = end_pfn;
    }

    // Tail not 2 MiB aligned.
    mr.save(pfn << PAGE_SHIFT, limit_pfn << PAGE_SHIFT, 0)?;

    if !after_bootmem {
        for range in mr.ranges.iter_mut().take(mr.len) {
            if page_size_mask & PAGE_SIZE_2M != 0 && range.page_size_mask & PAGE_SIZE_2M == 0 {
                let range_start = round_down(range.start, PMD_SIZE);
                let range_end = round_up(range.end, PMD_SIZE);
                if is_memory(range_start, range_end.wrapping_sub(range_start)) {
                    range.page_size_mask |= PAGE_SIZE_2M;
                }
            }
            if page_size_mask & PAGE_SIZE_1G != 0 && range.page_size_mask & PAGE_SIZE_1G == 0 {
                let range_start = round_down(range.start, PUD_SIZE);
                let range_end = round_up(range.end, PUD_SIZE);
                if is_memory(range_start, range_end.wrapping_sub(range_start)) {
                    range.page_size_mask |= PAGE_SIZE_1G;
                }
            }
        }
    }

    // Merge continuous ranges with identical masks.  Recheck the same slot
    // after a merge, as the C loop's i--/i++ pair does.
    let mut i = 0usize;
    while i + 1 < mr.len {
        if mr.ranges[i].end == mr.ranges[i + 1].start
            && mr.ranges[i].page_size_mask == mr.ranges[i + 1].page_size_mask
        {
            let old_start = mr.ranges[i].start;
            mr.ranges.copy_within(i + 1..mr.len, i);
            mr.ranges[i].start = old_start;
            mr.len -= 1;
            mr.ranges[mr.len] = MapRange::default();
        } else {
            i += 1;
        }
    }
    Ok(mr)
}

/// One `struct range` in the pinned `pfn_mapped[]` array.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PfnRange {
    pub start: u64,
    pub end: u64,
}

impl PfnRange {
    pub const fn new(start: u64, end: u64) -> Self {
        Self { start, end }
    }
}

/// `pfn_mapped[]` plus the two high-water marks.  Insertion uses the same
/// overlap/adjacency merging and subsequent sort as `add_range_with_merge`
/// and `clean_sort_range` in `kernel/range.c`.
pub struct MappedRanges {
    ranges: [PfnRange; PFN_MAPPED_CAP],
    len: usize,
    max_pfn: u64,
    max_low_pfn: u64,
}

impl MappedRanges {
    pub const fn new() -> Self {
        Self {
            ranges: [PfnRange::new(0, 0); PFN_MAPPED_CAP],
            len: 0,
            max_pfn: 0,
            max_low_pfn: 0,
        }
    }

    pub fn ranges(&self) -> &[PfnRange] {
        &self.ranges[..self.len]
    }

    pub fn max_pfn(&self) -> u64 {
        self.max_pfn
    }

    pub fn max_low_pfn(&self) -> u64 {
        self.max_low_pfn
    }

    /// `memory_map_top_down` resets only `max_pfn_mapped`; the interval list
    /// and `max_low_pfn_mapped` survive.
    pub fn reset_max_pfn(&mut self) {
        self.max_pfn = 0;
    }

    /// `add_pfn_range_mapped`.  A full array has the same bounded-add
    /// behavior as `add_range`: the new interval is not added, while the
    /// high-water marks are still updated.
    pub fn add(&mut self, mut start: u64, mut end: u64) {
        let high_start = start;
        let high_end = end;
        if start < end {
            let mut i = 0usize;
            while i < self.len {
                let common_start = self.ranges[i].start.max(start);
                let common_end = self.ranges[i].end.min(end);
                if common_start > common_end {
                    i += 1;
                    continue;
                }
                start = start.min(self.ranges[i].start);
                end = end.max(self.ranges[i].end);
                self.ranges.copy_within(i + 1..self.len, i);
                self.len -= 1;
                self.ranges[self.len] = PfnRange::default();
                // Do not advance: the C loop decrements then increments i.
            }
            if self.len < PFN_MAPPED_CAP {
                self.ranges[self.len] = PfnRange::new(start, end);
                self.len += 1;
            }
        }

        // clean_sort_range compacts and sorts by start.  Active entries are
        // already compacted here; insertion sort keeps this no_std and small.
        for i in 1..self.len {
            let value = self.ranges[i];
            let mut j = i;
            while j > 0 && self.ranges[j - 1].start > value.start {
                self.ranges[j] = self.ranges[j - 1];
                j -= 1;
            }
            self.ranges[j] = value;
        }

        self.max_pfn = self.max_pfn.max(high_end);
        if high_start < (1u64 << (32 - PAGE_SHIFT)) {
            self.max_low_pfn = self
                .max_low_pfn
                .max(high_end.min(1u64 << (32 - PAGE_SHIFT)));
        }
    }

    /// `pfn_range_is_mapped`: one interval must contain the complete range;
    /// this is deliberately not a union of separately stored intervals.
    pub fn contains(&self, start: u64, end: u64) -> bool {
        self.ranges()
            .iter()
            .any(|range| start >= range.start && end <= range.end)
    }
}

impl Default for MappedRanges {
    fn default() -> Self {
        Self::new()
    }
}

/// Apply `early_param_on_off` for `gbpages` in the pinned configuration.
pub fn gbpages_enabled(cmdline: &[u8]) -> bool {
    let mut args = cmdline::NextArg::new(cmdline);
    let mut enabled = true;
    while let Some(arg) = args.next_arg() {
        match args.param(&arg) {
            b"--" if arg.value.is_none() => break,
            b"nogbpages" => enabled = false,
            b"gbpages" => enabled = true,
            _ => {}
        }
    }
    enabled
}

/// Early `alloc_low_pages` cursor and mapped-range state.  The payload keeps
/// this in `F16C_PGT_STATE`; host tests can drive the same state machine with
/// a backend instead of raw memory.
#[derive(Clone, Copy, Debug)]
pub struct LowPagesState {
    pub start: u64,
    pub end: u64,
    pub top: u64,
    pub min_pfn_mapped: u64,
    pub max_pfn_mapped: u64,
    pub max_low_pfn_mapped: u64,
    pub can_use_brk_pgt: bool,
    pub after_bootmem: bool,
}

impl LowPagesState {
    pub const fn new() -> Self {
        Self {
            start: 0,
            end: 0,
            top: 0,
            min_pfn_mapped: 0,
            max_pfn_mapped: 0,
            max_low_pfn_mapped: 0,
            can_use_brk_pgt: true,
            after_bootmem: false,
        }
    }
}

impl Default for LowPagesState {
    fn default() -> Self {
        Self::new()
    }
}

/// Allocation backends for `alloc_low_pages`.  Early allocations are zeroed
/// by `zero`; the after-bootmem backend returns an already zeroed run from
/// `__get_free_pages(GFP_ATOMIC | __GFP_ZERO, get_order(bytes))`.
pub trait LowPagesBackend {
    fn memblock_alloc(&mut self, size: u64, align: u64, start: u64, end: u64) -> u64;
    fn extend_brk(&mut self, size: u64, align: u64) -> u64;
    fn alloc_pages(&mut self, bytes: u64) -> u64;
    fn zero(&mut self, physical: u64, bytes: u64);
}

/// `alloc_low_pages` (init.c:126-167), with allocation policy kept behind a
/// backend.  The early path uses the brk PFN cursor first, then mapped-range
/// memblock allocation, then `extend_brk`; the after-bootmem path delegates
/// to the buddy allocator and does not touch the early cursor.
pub fn alloc_low_pages<B: LowPagesBackend>(
    state: &mut LowPagesState,
    backend: &mut B,
    num: usize,
) -> Result<u64, MapError> {
    let pages = u64::try_from(num).map_err(|_| MapError::Invalid)?;
    let bytes = pages.checked_mul(PAGE_SIZE).ok_or(MapError::Invalid)?;
    if state.after_bootmem {
        if pages == 0 {
            // get_order(0) is undefined in the pinned helper.
            return Err(MapError::Invalid);
        }
        let base = backend.alloc_pages(bytes);
        return if base == 0 {
            Err(MapError::NoMemory)
        } else {
            Ok(base)
        };
    }
    if pages == 0 {
        return Ok(state.end.wrapping_shl(12));
    }
    let next_end = state.end.checked_add(pages).ok_or(MapError::Invalid)?;
    let pfn = if next_end > state.top || !state.can_use_brk_pgt {
        let mut ret = 0u64;
        if state.min_pfn_mapped < state.max_pfn_mapped {
            ret = backend.memblock_alloc(
                bytes,
                PAGE_SIZE,
                state.min_pfn_mapped.wrapping_shl(12),
                state.max_pfn_mapped.wrapping_shl(12),
            );
        }
        if ret == 0 && state.can_use_brk_pgt {
            ret = backend.extend_brk(bytes, PAGE_SIZE);
        }
        if ret == 0 {
            return Err(MapError::NoMemory);
        }
        ret >> 12
    } else {
        let pfn = state.end;
        state.end = next_end;
        pfn
    };
    let base = pfn.checked_shl(12).ok_or(MapError::Invalid)?;
    backend.zero(base, bytes);
    Ok(base)
}

/// Physical early-memory operations needed by the mapper.  `allocate`
/// returns a zeroed frame (or a contiguous zeroed run), and `read`/`write`
/// address one 64-bit entry in that frame.  Implementations must keep every
/// returned frame alive and accessible for the whole mapping operation.
pub trait EarlyPageTableMemory {
    fn allocate(&mut self, pages: usize) -> Result<u64, MapError>;
    fn read(&self, physical: u64, index: usize) -> u64;
    fn write(&mut self, physical: u64, index: usize, value: u64);
}

/// Four-level kernel physical mapping builder.  The root is an existing
/// PML4 frame; `page_offset_base` is the runtime `__PAGE_OFFSET` value.
pub struct DirectMap<'a, M: EarlyPageTableMemory> {
    memory: &'a mut M,
    root: u64,
    page_offset_base: u64,
    page_size_mask: u32,
    after_bootmem: bool,
    mapped: &'a mut MappedRanges,
}

impl<'a, M: EarlyPageTableMemory> DirectMap<'a, M> {
    pub fn new(
        memory: &'a mut M,
        root: u64,
        page_offset_base: u64,
        page_size_mask: u32,
        after_bootmem: bool,
        mapped: &'a mut MappedRanges,
    ) -> Result<Self, MapError> {
        if root & (PAGE_SIZE - 1) != 0 || page_offset_base & (PUD_SIZE - 1) != 0 {
            return Err(MapError::Invalid);
        }
        Ok(Self {
            memory,
            root,
            page_offset_base,
            page_size_mask,
            after_bootmem,
            mapped,
        })
    }

    /// High-water marks after the last completed `init_memory_mapping`.
    /// The payload mirrors these into its allocator cursor without holding
    /// a second mutable reference to `mapped` during allocation.
    pub fn high_water(&self) -> (u64, u64) {
        (self.mapped.max_pfn(), self.mapped.max_low_pfn())
    }

    /// Clear RW and dirty on the existing direct alias of a mapped kernel
    /// range. The caller serializes table changes and supplies the full TLB
    /// invalidation required both after splitting and after changing rights.
    pub fn protect_readonly(
        &mut self,
        start: u64,
        end: u64,
        mut flush: impl FnMut(),
    ) -> Result<(), MapError> {
        if start > end || end > ADDR_MASK + PAGE_SIZE || (start | end) & (PAGE_SIZE - 1) != 0 {
            return Err(MapError::Invalid);
        }
        let mut physical = start;
        while physical < end {
            match self.protect_leaf(physical, end, &mut flush) {
                Ok(next) => physical = next,
                Err(error) => {
                    // An earlier leaf can already have changed permissions.
                    flush();
                    return Err(error);
                }
            }
        }
        if start != end {
            flush();
        }
        Ok(())
    }

    fn protect_leaf(
        &mut self,
        physical: u64,
        end: u64,
        flush: &mut impl FnMut(),
    ) -> Result<u64, MapError> {
        let virtual_address = self.page_offset_base.wrapping_add(physical);
        let mut table = self.root;
        for shift in [PGDIR_SHIFT, PUD_SHIFT, PMD_SHIFT, PAGE_SHIFT] {
            let slot = index(virtual_address, shift);
            let entry = self.memory.read(table, slot);
            if entry & PTE_PRESENT == 0 {
                return Err(MapError::Invalid);
            }
            if shift == PAGE_SHIFT || (shift != PGDIR_SHIFT && entry & PTE_PS != 0) {
                let size = 1 << shift;
                let base = round_down(physical, size);
                let next = base + size;
                let readonly = entry & !(PTE_RW | PTE_DIRTY);
                if readonly == entry || (physical == base && end >= next) {
                    if readonly != entry {
                        self.memory.write(table, slot, readonly);
                    }
                    return Ok(next.min(end));
                }
                let address_mask = ADDR_MASK & !(size - 1);
                let mut protection = entry & !address_mask;
                let child_size = size / PTRS_PER_TABLE as u64;
                if child_size == PAGE_SIZE {
                    // The PAT bit is bit 12 on a huge leaf and bit 7 on a PTE.
                    protection &= !(PTE_PS | PTE_PAT_LARGE);
                    if entry & PTE_PAT_LARGE != 0 {
                        protection |= PTE_PS;
                    }
                }
                let child = self.allocate_table()?;
                let base = entry & address_mask;
                for index in 0..PTRS_PER_TABLE {
                    self.memory.write(
                        child,
                        index,
                        (base + index as u64 * child_size) | protection,
                    );
                }
                self.memory
                    .write(table, slot, child | (TABLE_FLAGS & !PTE_USER));
                // Keep the old translations and attributes equivalent across
                // the split, then invalidate before tightening any child.
                flush();
                table = child;
            } else {
                table = self.child(entry)?;
            }
        }
        Err(MapError::Invalid)
    }

    fn child(&self, entry: u64) -> Result<u64, MapError> {
        let child = entry & ADDR_MASK;
        if child == 0 || child & (PAGE_SIZE - 1) != 0 || entry & PTE_PRESENT == 0 {
            return Err(MapError::Invalid);
        }
        Ok(child)
    }

    fn allocate_table(&mut self) -> Result<u64, MapError> {
        let page = self.memory.allocate(1)?;
        if page == 0 || page & (PAGE_SIZE - 1) != 0 {
            return Err(MapError::Invalid);
        }
        Ok(page)
    }

    fn clear_if_unmapped(
        &mut self,
        table: u64,
        slot: usize,
        start: u64,
        end: u64,
        ram_or_acpi: &impl Fn(u64, u64) -> bool,
    ) {
        if !self.after_bootmem && !ram_or_acpi(start, end) {
            self.memory.write(table, slot, 0);
        }
    }

    fn phys_pte_init(
        &mut self,
        table: u64,
        mut paddr: u64,
        paddr_end: u64,
        prot: u64,
        ram_or_acpi: &impl Fn(u64, u64) -> bool,
    ) -> Result<u64, MapError> {
        let mut paddr_last = paddr_end;
        let mut i = index(self.page_offset_base.wrapping_add(paddr), PAGE_SHIFT);
        while i < PTRS_PER_TABLE {
            let paddr_next = next_boundary(paddr, PAGE_SIZE);
            if paddr >= paddr_end {
                self.clear_if_unmapped(table, i, paddr & !(PAGE_SIZE - 1), paddr_next, ram_or_acpi);
                i += 1;
                paddr = paddr_next;
                continue;
            }
            let old = self.memory.read(table, i);
            if old != 0 {
                // Existing mappings are reused, including their permissions.
                i += 1;
                paddr = paddr_next;
                continue;
            }
            self.memory
                .write(table, i, (paddr & ADDR_MASK) | prot | PTE_PRESENT);
            paddr_last = paddr_next;
            i += 1;
            paddr = paddr_next;
        }
        Ok(paddr_last)
    }

    fn phys_pmd_init(
        &mut self,
        table: u64,
        mut paddr: u64,
        paddr_end: u64,
        page_size_mask: u32,
        prot: u64,
        ram_or_acpi: &impl Fn(u64, u64) -> bool,
    ) -> Result<u64, MapError> {
        let mut paddr_last = paddr_end;
        let mut i = index(self.page_offset_base.wrapping_add(paddr), PMD_SHIFT);
        while i < PTRS_PER_TABLE {
            let paddr_next = next_boundary(paddr, PMD_SIZE);
            if paddr >= paddr_end {
                self.clear_if_unmapped(
                    table,
                    i,
                    paddr & !((PMD_SIZE) - 1),
                    paddr_next,
                    ram_or_acpi,
                );
                i += 1;
                paddr = paddr_next;
                continue;
            }
            let old = self.memory.read(table, i);
            let mut new_prot = prot;
            if old != 0 {
                if old & PTE_PS == 0 {
                    let pte_table = self.child(old)?;
                    paddr_last =
                        self.phys_pte_init(pte_table, paddr, paddr_end, prot, ram_or_acpi)?;
                    i += 1;
                    paddr = paddr_next;
                    continue;
                }
                if page_size_mask & PAGE_SIZE_2M != 0 {
                    paddr_last = paddr_next;
                    i += 1;
                    paddr = paddr_next;
                    continue;
                }
                // Split an existing huge PMD into 4 KiB leaves, preserving
                // its protection and PAT attributes across the page-size change.
                new_prot = protval_large_2_4k(old & (!ADDR_MASK | PTE_PAT_LARGE));
            }
            if page_size_mask & PAGE_SIZE_2M != 0 {
                let large_prot = protval_4k_2_large(new_prot & !ADDR_MASK) | PTE_PS | PTE_PRESENT;
                self.memory.write(
                    table,
                    i,
                    (round_down(paddr, PMD_SIZE) & ADDR_MASK) | large_prot,
                );
                paddr_last = paddr_next;
                i += 1;
                paddr = paddr_next;
                continue;
            }
            let pte_table = self.allocate_table()?;
            paddr_last = self.phys_pte_init(pte_table, paddr, paddr_end, new_prot, ram_or_acpi)?;
            self.memory.write(table, i, pte_table | TABLE_FLAGS);
            i += 1;
            paddr = paddr_next;
        }
        Ok(paddr_last)
    }

    fn phys_pud_init(
        &mut self,
        table: u64,
        mut paddr: u64,
        paddr_end: u64,
        page_size_mask: u32,
        prot: u64,
        ram_or_acpi: &impl Fn(u64, u64) -> bool,
    ) -> Result<u64, MapError> {
        let mut paddr_last = paddr_end;
        let mut i = index(self.page_offset_base.wrapping_add(paddr), PUD_SHIFT);
        while i < PTRS_PER_TABLE {
            let paddr_next = next_boundary(paddr, PUD_SIZE);
            if paddr >= paddr_end {
                self.clear_if_unmapped(table, i, paddr & !(PUD_SIZE - 1), paddr_next, ram_or_acpi);
                i += 1;
                paddr = paddr_next;
                continue;
            }
            let old = self.memory.read(table, i);
            let mut new_prot = prot;
            if old != 0 {
                if old & PTE_PS == 0 {
                    let pmd_table = self.child(old)?;
                    paddr_last = self.phys_pmd_init(
                        pmd_table,
                        paddr,
                        paddr_end,
                        page_size_mask,
                        prot,
                        ram_or_acpi,
                    )?;
                    i += 1;
                    paddr = paddr_next;
                    continue;
                }
                if page_size_mask & PAGE_SIZE_1G != 0 {
                    paddr_last = paddr_next;
                    i += 1;
                    paddr = paddr_next;
                    continue;
                }
                // Split an existing 1 GiB PUD into lower leaves, carrying
                // its PAT bit in 4 KiB prot form for phys_pmd_init/phys_pte_init.
                new_prot = protval_large_2_4k(old & (!ADDR_MASK | PTE_PAT_LARGE));
            }
            if page_size_mask & PAGE_SIZE_1G != 0 {
                let large_prot = protval_4k_2_large(new_prot & !ADDR_MASK) | PTE_PS | PTE_PRESENT;
                self.memory.write(
                    table,
                    i,
                    (round_down(paddr, PUD_SIZE) & ADDR_MASK) | large_prot,
                );
                paddr_last = paddr_next;
                i += 1;
                paddr = paddr_next;
                continue;
            }
            let pmd_table = self.allocate_table()?;
            paddr_last = self.phys_pmd_init(
                pmd_table,
                paddr,
                paddr_end,
                page_size_mask,
                new_prot,
                ram_or_acpi,
            )?;
            self.memory.write(table, i, pmd_table | TABLE_FLAGS);
            i += 1;
            paddr = paddr_next;
        }
        Ok(paddr_last)
    }

    /// `kernel_physical_mapping_init` for four-level paging.  New upper
    /// tables are populated before their parent entry is published; existing
    /// mappings are reused rather than replaced.
    pub fn kernel_physical_mapping_init(
        &mut self,
        paddr_start: u64,
        paddr_end: u64,
        page_size_mask: u32,
        prot: u64,
        ram_or_acpi: &impl Fn(u64, u64) -> bool,
    ) -> Result<u64, MapError> {
        if paddr_start >= paddr_end {
            return Ok(paddr_end);
        }
        let vaddr_start = self.page_offset_base.wrapping_add(paddr_start);
        let vaddr_end = self.page_offset_base.wrapping_add(paddr_end);
        if vaddr_end < vaddr_start {
            return Err(MapError::Invalid);
        }
        let mut paddr_last = paddr_end;
        let mut vaddr = vaddr_start;
        while vaddr < vaddr_end {
            let slot = index(vaddr, PGDIR_SHIFT);
            // `__pa(vaddr)` is the physical address at this PGD boundary;
            // it is not always the original paddr_start.
            let paddr = vaddr.wrapping_sub(self.page_offset_base);
            let old = self.memory.read(self.root, slot);
            let pud_table = if old != 0 {
                self.child(old)?
            } else {
                let table = self.allocate_table()?;
                // Populate first, then publish the new PGD entry.
                paddr_last =
                    self.phys_pud_init(table, paddr, paddr_end, page_size_mask, prot, ram_or_acpi)?;
                self.memory.write(self.root, slot, table | TABLE_FLAGS);
                vaddr = next_boundary(vaddr, PGDIR_SIZE);
                continue;
            };
            paddr_last = self.phys_pud_init(
                pud_table,
                paddr,
                paddr_end,
                page_size_mask,
                prot,
                ram_or_acpi,
            )?;
            vaddr = next_boundary(vaddr, PGDIR_SIZE);
        }
        Ok(paddr_last)
    }

    /// `init_memory_mapping`: split, populate each range, then publish the
    /// resulting PFN interval and return its last mapped PFN.
    pub fn init_memory_mapping(
        &mut self,
        start: u64,
        end: u64,
        prot: u64,
        is_memory: impl Fn(u64, u64) -> bool,
        ram_or_acpi: impl Fn(u64, u64) -> bool,
    ) -> Result<u64, MapError> {
        let split = split_mem_range(
            start,
            end,
            self.page_size_mask,
            self.after_bootmem,
            is_memory,
        )?;
        let mut ret = 0u64;
        for range in split.as_slice() {
            ret = self.kernel_physical_mapping_init(
                range.start,
                range.end,
                range.page_size_mask,
                prot,
                &ram_or_acpi,
            )?;
        }
        self.mapped.add(pfn_down(start), pfn_down(ret));
        Ok(pfn_down(ret))
    }
}

// Keep the existing PMD constant tied to the direct-map implementation.
const _: () = assert!(PMD_SHIFT == 21);
const _: () =
    assert!(PAGE_KERNEL == (PTE_PRESENT | PTE_RW | PTE_ACCESSED | PTE_DIRTY | PTE_GLOBAL | PTE_NX));
