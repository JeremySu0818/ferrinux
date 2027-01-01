// SPDX-License-Identifier: GPL-2.0-only
//! Region-list model — a faithful subset of the baseline `memblock`
//! region machinery (`mm/memblock.c`, frozen tree v7.3.9
//! `d88db0afbbce`).
//!
//! # What is mirrored (with citations)
//!
//! - [`RegionList::add_memory`] and [`RegionList::add_with_node`] mirror
//!   `memblock_add_range` (memblock.c:610-714): the new range is merged into
//!   the sorted list so overlaps never modify
//!   pre-existing regions' coverage and the list stays *minimal* (all
//!   neighbouring compatible regions merged — `memblock_merge_regions`,
//!   memblock.c:535-562, merges when `this->base + this->size ==
//!   next->base` and node/flags match). The baseline reaches that state by
//!   splitting the new range around existing regions and inserting only the
//!   gap portions; this crate reaches the same final list by inserting the
//!   range at its sorted position and running a compatible-merge pass. For a
//!   fixed node/flag input, the gap provenance and existing-region preservation
//!   determine the result; coverage alone is not sufficient once node identity
//!   can differ (verified by the crafted overlap/bridge/span and node tests).
//!   The
//!   baseline's internal temporary peak of `2*cnt+1` regions (its
//!   direct-insert room test, memblock.c:642-643) is an artifact of its
//!   fixed-array resize protocol, not of the observable result. The older
//!   `add`/`add_with_flags` entry points remain explicit single-node
//!   compatibility wrappers; they are not the pinned `memblock_add` default.
//! - `memblock_cap_size` (memblock.c:190-193) is an overflow guard only
//!   (`*size = min(*size, PHYS_ADDR_MAX - base)`); it does NOT cap the
//!   region at `memblock.current_limit`. `current_limit` (set to
//!   `ISA_END_ADDRESS` in `e820__memblock_setup`, e820.c:1319) constrains
//!   only memblock's own *allocations* and region-array *resizing*
//!   (memblock.c:316,471-475,1683-1684) — never the base/size of an added
//!   region. Hence `add` here is uncapped.
//! - [`RegionList::remove`] mirrors `memblock_remove_range` (the operation
//!   `memblock_phys_free`, memblock.c:988-1005, invokes on the reserved list
//!   during early boot): the range is excised, straddling regions split,
//!   covered regions dropped.
//! - Page accounting mirrors `__next_mem_pfn_range` (memblock.c:1446-1472):
//!   a region `[base, base+size)` contributes `PFN_DOWN(base+size) -
//!   PFN_UP(base)` pages (page-granular; sub-page edges dropped, empty
//!   regions skipped). This is the exact quantity `for_each_mem_pfn_range`
//!   feeds to `__absent_pages_in_range` (mm_init.c:1161-1175) and
//!   `get_pfn_range_for_nid` (mm_init.c:1638-1653).
//!
//! # Recorded out-of-slice simplifications (design note §3.5 / §4)
//!
//! - **Array resize/doubling.** The baseline's fixed region array grows via
//!   `memblock_double_array` (memblock.c:429-525). [`RegionList`] starts with
//!   the same 128-entry inline array, but a boot-installed grower can replace
//!   it with a page-aligned, memblock-allocated array. The grower receives the
//!   original pending range and may reenter the two live lists; bounded
//!   borrows end before that callback. Standalone lists without a grower keep
//!   the explicit [`MemblockError::NoRoom`] boundary.
//! - **Node identity is explicit.** [`RegionList::add_with_node`] and
//!   [`RegionList::set_node`] mirror the pinned `nid` argument and
//!   `memblock_set_node` operation (memblock.c:610-714, 1477-1505). The
//!   existing `add`/`add_with_flags` helpers retain their single-node (`nid=0`)
//!   compatibility behavior for older callers; pinned production callers use
//!   `add_memory`, `reserve`, `reserve_with_flags`, or `add_with_node`.
//!   `MAX_NUMNODES` is 64 for the pinned `CONFIG_NODES_SHIFT=6` configuration,
//!   and `NUMA_NO_NODE` is -1.
//! - **No movable-node / bottom-up allocation semantics.** `memblock.bottom_up`
//!   is `false` and never set in the kernel proper (memblock.c:138
//!   initializer; the only `memblock_set_bottom_up` callers are the KUnit
//!   tests under tools/testing/memblock/ — grep-verified 2026-12-17), so
//!   the slice's allocation search is top-down only ([`crate::alloc`]); the
//!   bottom-up search (memblock.c:220-251) and the ascending
//!   `__next_mem_range` twin (memblock.c:1274-1345) are unreachable there
//!   and not mirrored (recorded, not silent). Movable-node semantics
//!   (e820.c:1310-1311, CONFIG_MEMORY_HOTPLUG) are likewise not mirrored.
//! - **Region flags are retained.** The baseline distinguishes
//!   `MEMBLOCK_RSRV_KERN` / `MEMBLOCK_RSRV_NOINIT` / `MEMBLOCK_RSRV_HUGETLB`
//!   (memblock.c:1156-1173) and refuses to merge regions with differing
//!   flags/node (memblock.c:547-550). The slice preserves those boundaries;
//!   page counts remain flag-invariant, while `reserved_kern_size` consumes
//!   the flags directly.
//! - **Incremental `total_size` is observable.** The baseline tracks it at
//!   insertion/removal (memblock.c:591/366), but `memblock_trim_memory`
//!   changes a nonempty region without updating it (memblock.c:2171-2173).
//!   The slice keeps the same field semantics rather than recomputing a sum.
//! - **Allocation**: mirrored in [`crate::alloc`] (M-B.7 — the
//!   `relocate_initrd` chain: `__next_mem_range_rev`, top-down find,
//!   `memblock_alloc_range_nid` slice, `memblock_phys_free` early-boot
//!   branch). The easy-case path (initrd inside RAM) performs no
//!   allocation; the hard path is boot-unreachable under the fixed QEMU
//!   harness (design §3.6 decision 7) — its differential evidence is the
//!   C-oracle leg (M-B.7c).

use core::cmp::{max, min};
use core::ffi::c_void;

/// Page shift for x86_64 (include/asm-generic/page_types.h /
/// arch/x86: PAGE_SHIFT = 12). The `K()` macro of the "Memory:" line is
/// `x << (PAGE_SHIFT - 10)` = `x << 2` (mm/internal.h:747).
pub const PAGE_SHIFT: u32 = 12;
pub const PAGE_SIZE: u64 = 1 << PAGE_SHIFT;

/// Initial region-array capacity, matching the baseline's bootstrap
/// `INIT_MEMBLOCK_REGIONS` (128). A grower may replace this inline storage;
/// standalone lists without one report [`MemblockError::NoRoom`].
pub const MEMBLOCK_MAX_REGIONS: usize = 128;

/// `enum memblock_flags` values used by the reserved-region accounting.
/// Keep the bit values identical to include/linux/memblock.h.
pub const MEMBLOCK_NONE: u32 = 0x00;
pub const MEMBLOCK_RSRV_NOINIT: u32 = 0x10;
pub const MEMBLOCK_RSRV_KERN: u32 = 0x20;
pub const MEMBLOCK_RSRV_HUGETLB: u32 = 0x80;

/// `NUMA_NO_NODE`: the all-node selector used by plain and kernel reservations.
pub const NUMA_NO_NODE: i32 = -1;
/// `MAX_NUMNODES` for the pinned `CONFIG_NODES_SHIFT=6` configuration.
pub const MAX_NUMNODES: i32 = 1 << 6;

/// `MEMBLOCK_ALLOC_ANYWHERE` (`~(phys_addr_t)0`) for whole-list accounting.
pub const MEMBLOCK_ALLOC_ANYWHERE: u64 = u64::MAX;

/// `PFN_UP(x)` — first page index whose page can contain byte `x`
/// (include/linux/pfn.h: `#define PFN_UP(x) (((x) + PAGE_SIZE - 1) >> PAGE_SHIFT)`).
#[inline]
pub const fn pfn_up(x: u64) -> u64 {
    x.wrapping_add(PAGE_SIZE - 1) >> PAGE_SHIFT
}

/// `PFN_DOWN(x)` — page index containing byte `x`
/// (`#define PFN_DOWN(x) ((x) >> PAGE_SHIFT)`).
#[inline]
pub const fn pfn_down(x: u64) -> u64 {
    x >> PAGE_SHIFT
}

/// One memblock region `[base, base + size)` — C layout of
/// `struct memblock_region` with `CONFIG_NUMA=y`. Flags and node identity are
/// part of region identity: Linux does not merge adjacent regions with
/// different values, and reserved-kernel accounting depends on the flags.
/// Insertions and node reassignment carry the pinned node identity explicitly;
/// the compatibility constructors retain `nid=0` for older single-node users.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Region {
    pub base: u64,
    pub size: u64,
    pub flags: u32,
    pub nid: i32,
}

const _: () = assert!(core::mem::size_of::<Region>() == 24);
const _: () = assert!(core::mem::align_of::<Region>() == 8);

impl Region {
    #[inline]
    pub const fn new(base: u64, size: u64) -> Self {
        Self::with_flags(base, size, MEMBLOCK_NONE)
    }

    #[inline]
    pub const fn with_flags(base: u64, size: u64, flags: u32) -> Self {
        Self {
            base,
            size,
            flags,
            nid: 0,
        }
    }

    #[inline]
    pub const fn with_node(base: u64, size: u64, flags: u32, nid: i32) -> Self {
        Self {
            base,
            size,
            flags,
            nid,
        }
    }
    /// End address (exclusive) — `base + size`.
    #[inline]
    pub fn end(self) -> u64 {
        self.base.wrapping_add(self.size)
    }
    /// Pages this region contributes under `__next_mem_pfn_range`
    /// semantics: `PFN_DOWN(end) - PFN_UP(base)`, saturating at 0 for
    /// sub-page / empty regions (memblock.c:1466-1469 skips ranges whose
    /// end pfn does not exceed the start pfn).
    #[inline]
    pub fn pages(self) -> u64 {
        let start = pfn_up(self.base);
        let end = pfn_down(self.end());
        end.saturating_sub(start)
    }
}

/// The two region arrays used by the x86 early-boot memblock owner.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RegionListKind {
    Memory,
    Reserved,
}

impl RegionListKind {
    /// The pinned `%s` operand in resize diagnostics.
    pub const fn name_bytes(self) -> &'static [u8] {
        match self {
            Self::Memory => b"memory",
            Self::Reserved => b"reserved",
        }
    }
}

/// Errors from a region-list mutation or replacement-array allocation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MemblockError {
    /// A standalone list has no grower, or a grower did not increase capacity.
    NoRoom,
    /// `memblock_double_array` could not find/allocate its replacement array.
    ResizeFailed {
        kind: RegionListKind,
        old: usize,
        new: usize,
    },
    /// Resize was requested before `memblock_allow_resize`.
    ResizeDisabled { kind: RegionListKind },
    /// Reserving the replacement array failed after publication; pinned C
    /// reaches `BUG_ON(memblock_reserve_kern(...))` on this path.
    ResizeReserveFailed { kind: RegionListKind },
}

/// Boot-specific replacement-array grower. Installing one is unsafe because
/// the callback can reenter the two live lists while an outer mutation is in
/// progress. The callback must use only the supplied raw list pointer and its
/// context, must not retain references, and must preserve the single-boot-thread
/// ownership contract.
pub type RegionGrowFn = unsafe fn(
    context: *mut c_void,
    list: *mut RegionList,
    new_area_start: u64,
    new_area_size: u64,
) -> Result<(), MemblockError>;

#[derive(Clone, Copy, Debug)]
pub struct RegionGrower {
    context: *mut c_void,
    function: Option<RegionGrowFn>,
}

impl RegionGrower {
    const fn empty() -> Self {
        Self {
            context: core::ptr::null_mut(),
            function: None,
        }
    }

    pub const fn new(context: *mut c_void, function: RegionGrowFn) -> Self {
        Self {
            context,
            function: Some(function),
        }
    }
}

/// A dynamically allocated replacement array. A null `ptr` denotes the
/// inline bootstrap array; `base`/`alloc_size` describe its memblock
/// reservation when it was dynamically allocated.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DynamicRegionArray {
    pub(crate) ptr: *mut Region,
    pub(crate) max: usize,
    pub(crate) base: u64,
    pub(crate) alloc_size: u64,
}

impl DynamicRegionArray {
    const fn empty() -> Self {
        Self {
            ptr: core::ptr::null_mut(),
            max: 0,
            base: 0,
            alloc_size: 0,
        }
    }
}

/// A sorted, disjoint, minimal list of physical-address regions — the
/// mirror of one `struct memblock_type` (`.regions` / `.cnt` / `.total_size`)
/// for the address-payload subset. Two instances model the baseline's
/// `memblock.memory` and `memblock.reserved` (the two types the x86 early
/// flow touches; `memblock.physmem` is x86-32-only, CONFIG_HAVE_MEMBLOCK_PHYS_MAP).
#[derive(Debug)]
pub struct RegionList {
    regions: [Region; MEMBLOCK_MAX_REGIONS],
    dynamic: DynamicRegionArray,
    grower: RegionGrower,
    cnt: usize,
    /// Incremental `memblock_type.total_size`.  It is deliberately not
    /// recomputed from `regions`: `memblock_trim_memory` changes a region's
    /// base/size without updating this field in the pinned implementation.
    total_size: u64,
}

impl RegionList {
    /// Empty list with the pinned 128-entry bootstrap array. `const` so the
    /// payload can place instances in `static mut` bss without a heap.
    pub const fn new() -> Self {
        Self {
            regions: [Region::new(0, 0); MEMBLOCK_MAX_REGIONS],
            dynamic: DynamicRegionArray::empty(),
            grower: RegionGrower::empty(),
            cnt: 0,
            total_size: 0,
        }
    }

    /// Current array capacity (`type->max` in the pinned implementation).
    pub fn max(&self) -> usize {
        if self.dynamic.ptr.is_null() {
            MEMBLOCK_MAX_REGIONS
        } else {
            self.dynamic.max
        }
    }

    /// Install the boot grower. The context and callback must remain valid for
    /// every later mutation of this list. The callback may reenter only through
    /// the raw list pointer supplied to it; no safe reference or iterator to
    /// either live list may be retained across that callback. The boot caller
    /// must derive its context pointers from the active list borrows, rather
    /// than creating independent aliases to the static owners.
    ///
    /// # Safety
    /// The caller must uphold the single-boot-thread ownership, pointer
    /// provenance, reentrancy, and lifetime invariants documented above.
    pub unsafe fn set_grower(&mut self, context: *mut c_void, function: RegionGrowFn) {
        self.grower = RegionGrower::new(context, function);
    }

    pub(crate) fn raw_regions_ptr(&self) -> *mut Region {
        if self.dynamic.ptr.is_null() {
            self.regions.as_ptr() as *mut Region
        } else {
            self.dynamic.ptr
        }
    }

    /// Publish a replacement array after copying and zeroing it. The caller
    /// proves that `new` has doubled capacity, is aligned and writable for
    /// `new.max` regions, and does not overlap the old array. The old dynamic
    /// descriptor is returned so the allocator can release its reservation.
    pub(crate) unsafe fn install_dynamic_array(
        &mut self,
        new: DynamicRegionArray,
    ) -> Option<DynamicRegionArray> {
        let old_max = self.max();
        assert_eq!(
            new.max,
            old_max.checked_mul(2).expect("region capacity overflow")
        );
        assert!(!new.ptr.is_null());
        assert_eq!(new.ptr.align_offset(core::mem::align_of::<Region>()), 0);
        assert!(new.alloc_size >= (new.max as u64) * (core::mem::size_of::<Region>() as u64));
        let old_ptr = self.raw_regions_ptr();
        unsafe {
            core::ptr::copy_nonoverlapping(old_ptr, new.ptr, old_max);
            core::ptr::write_bytes(new.ptr.add(old_max), 0, old_max);
        }
        let old = if self.dynamic.ptr.is_null() {
            None
        } else {
            Some(self.dynamic)
        };
        self.dynamic = new;
        old
    }

    fn regions(&self) -> &[Region] {
        if self.dynamic.ptr.is_null() {
            &self.regions[..self.cnt]
        } else {
            // SAFETY: dynamic installation proves the pointer, extent,
            // alignment and initialization; `cnt` never exceeds `max`.
            unsafe { core::slice::from_raw_parts(self.dynamic.ptr, self.cnt) }
        }
    }

    fn regions_mut(&mut self) -> &mut [Region] {
        let max = self.max();
        if self.dynamic.ptr.is_null() {
            &mut self.regions[..max]
        } else {
            // SAFETY: as in `regions`, with exclusive access through `&mut
            // self`; the full capacity is needed for right-shift insertion.
            unsafe { core::slice::from_raw_parts_mut(self.dynamic.ptr, max) }
        }
    }

    /// Number of regions currently stored.
    #[inline]
    pub fn cnt(&self) -> usize {
        self.cnt
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.cnt == 0
    }

    /// Region `i` (None if out of range).
    #[inline]
    pub fn get(&self, i: usize) -> Option<Region> {
        if i < self.cnt {
            Some(self.regions()[i])
        } else {
            None
        }
    }

    /// Iterate the stored regions (in sorted order).
    #[inline]
    pub fn iter(&self) -> core::slice::Iter<'_, Region> {
        self.regions().iter()
    }

    /// The incremental `type->total_size` field (memblock.c:591/630).
    /// Unlike a sum over the current regions, this preserves the pinned
    /// partial-page trim behavior, which changes a region without changing
    /// this field.
    pub fn total_size(&self) -> u64 {
        self.total_size
    }

    /// `memblock_reserved_kern_size`: sum the portions at or below `limit`
    /// of reserved regions carrying `MEMBLOCK_RSRV_KERN`.  Plain reservations
    /// and other reservation flags do not contribute, even when they overlap
    /// a kernel reservation.
    pub fn reserved_kern_size(&self, limit: u64) -> u64 {
        let mut total = 0u64;
        for region in self.iter() {
            if region.base > limit {
                break;
            }
            let mut size = region.size;
            if region.end() > limit {
                size = limit - region.base;
            }
            if region.flags & MEMBLOCK_RSRV_KERN != 0 {
                total = total.wrapping_add(size);
            }
        }
        total
    }

    /// Total pages under `__next_mem_pfn_range` semantics — the quantity
    /// that feeds `node_present_pages` / `get_num_physpages` (the "Memory:"
    /// line's `K(physpages)` total).
    pub fn page_count(&self) -> u64 {
        let mut t = 0u64;
        for r in self.iter() {
            t = t.wrapping_add(r.pages());
        }
        t
    }

    /// `memblock_cap_size` (memblock.c:190-193): clamp `size` so
    /// `base + size` does not wrap. Returns the clamped size.
    #[inline]
    fn cap_size(base: u64, size: u64) -> u64 {
        min(size, u64::MAX - base)
    }

    /// Add `[base, base + size)` with the legacy single-node identity (`nid=0`).
    /// New pinned callers should use [`RegionList::add_memory`] or
    /// [`RegionList::add_with_node`] so the node is not silently collapsed.
    pub fn add(&mut self, base: u64, size: u64) -> Result<(), MemblockError> {
        self.add_with_flags(base, size, MEMBLOCK_NONE)
    }

    /// Add a memory region using `memblock_add`'s pinned `MAX_NUMNODES` node.
    pub fn add_memory(&mut self, base: u64, size: u64) -> Result<(), MemblockError> {
        self.add_with_node(base, size, MAX_NUMNODES, MEMBLOCK_NONE)
    }

    /// Add a plain reservation using `memblock_reserve`'s `NUMA_NO_NODE` node.
    pub fn reserve(&mut self, base: u64, size: u64) -> Result<(), MemblockError> {
        self.add_with_node(base, size, NUMA_NO_NODE, MEMBLOCK_NONE)
    }

    /// Add a reservation using the pinned `NUMA_NO_NODE` node and explicit flags.
    pub fn reserve_with_flags(
        &mut self,
        base: u64,
        size: u64,
        flags: u32,
    ) -> Result<(), MemblockError> {
        self.add_with_node(base, size, NUMA_NO_NODE, flags)
    }

    /// Add `[base, base + size)` with explicit flags and the legacy `nid=0`.
    /// This preserves the old single-node API; use [`RegionList::add_with_node`]
    /// for the pinned node-aware operation.
    pub fn add_with_flags(
        &mut self,
        base: u64,
        size: u64,
        flags: u32,
    ) -> Result<(), MemblockError> {
        self.add_with_node(base, size, 0, flags)
    }

    /// Mirror `memblock_add_range`/`__memblock_reserve` with an explicit node.
    pub fn add_with_node(
        &mut self,
        base: u64,
        size: u64,
        nid: i32,
        flags: u32,
    ) -> Result<(), MemblockError> {
        let list = core::ptr::addr_of_mut!(*self);
        // SAFETY: the raw pointer is derived from this exclusive borrow. The
        // wrapper does not use `self` again; raw growth retries use short
        // reborrows which end before every callback.
        unsafe { add_range_raw(list, base, size, nid, flags) }
    }

    /// One read-only (`insert == false`) or mutating (`insert == true`)
    /// pass of `memblock_add_range`'s gap insertion.  The first pass counts
    /// the required regions without changing the list; the second pass uses
    /// the same index transitions as the pinned loop.
    fn add_range_pass(
        &mut self,
        obase: u64,
        end: u64,
        nid: i32,
        flags: u32,
        insert: bool,
    ) -> usize {
        let mut base = obase;
        let mut nr_new = 0usize;
        let mut idx = 0usize;
        while idx < self.cnt {
            let region = self.get(idx).expect("region index within list");
            let rbase = region.base;
            let rend = region.end();
            if rbase >= end {
                break;
            }
            if rend <= base {
                idx += 1;
                continue;
            }
            if rbase > base {
                nr_new += 1;
                if insert {
                    self.insert_region(idx, base, rbase - base, flags, nid);
                    // Skip the old region shifted by the insertion, just as
                    // the pinned `idx++` in memblock_insert_region does.
                    idx += 1;
                }
            }
            base = min(rend, end);
            idx += 1;
        }
        if base < end {
            nr_new += 1;
            if insert {
                self.insert_region(idx, base, end - base, flags, nid);
            }
        }
        nr_new
    }

    /// Insert one region after the caller's capacity precheck.  Keeping this
    /// operation infallible avoids a partially mutated list on an unexpected
    /// second-pass error; the assertion is an internal invariant, not a
    /// user-visible allocation result.
    fn insert_region(&mut self, idx: usize, base: u64, size: u64, flags: u32, nid: i32) {
        let cnt = self.cnt;
        assert!(idx <= cnt && cnt < self.max());
        {
            let regions = self.regions_mut();
            let mut i = cnt;
            while i > idx {
                regions[i] = regions[i - 1];
                i -= 1;
            }
            regions[idx] = Region::with_node(base, size, flags, nid);
        }
        self.cnt = cnt + 1;
        self.total_size = self.total_size.wrapping_add(size);
    }

    /// `memblock_remove_region`: subtract the removed region's current size,
    /// then close the array gap.  Keeping this as one operation is important
    /// after a partial trim, where `total_size` can differ from the region
    /// sum by design.
    fn remove_region_at(&mut self, idx: usize) {
        let cnt = self.cnt;
        assert!(idx < cnt);
        let removed = self.get(idx).expect("region index within list").size;
        self.total_size = self.total_size.wrapping_sub(removed);
        {
            let regions = self.regions_mut();
            let mut j = idx;
            while j + 1 < cnt {
                regions[j] = regions[j + 1];
                j += 1;
            }
            if cnt == 1 {
                regions[0] = Region::with_node(0, 0, MEMBLOCK_NONE, MAX_NUMNODES);
            }
        }
        self.cnt = cnt - 1;
    }

    /// Merge only adjacent regions with identical flags and node. The
    /// insertion pass has already removed overlaps, so no union of differently
    /// flagged coverage is permitted here.
    fn merge_compatible(&mut self) {
        let end = self.cnt;
        self.merge_compatible_range(0, end);
    }

    /// Port of `memblock_merge_regions` over the supplied isolated span. The
    /// preceding region is included when `start_rgn` is nonzero, exactly as in
    /// the pinned `start_rgn - 1` scan; `end_rgn` is the first excluded index.
    fn merge_compatible_range(&mut self, start_rgn: usize, end_rgn: usize) {
        if self.cnt == 0 {
            return;
        }
        let mut cnt = self.cnt;
        let mut i = if start_rgn == 0 { 0 } else { start_rgn - 1 };
        let mut end = end_rgn.min(cnt - 1);
        while i < end {
            let current = self.get(i).expect("region index within list");
            let next = self.get(i + 1).expect("region index within list");
            if current.end() == next.base && current.flags == next.flags && current.nid == next.nid
            {
                {
                    let regions = self.regions_mut();
                    regions[i].size = current.size.wrapping_add(next.size);
                    let mut j = i + 1;
                    while j + 1 < cnt {
                        regions[j] = regions[j + 1];
                        j += 1;
                    }
                }
                cnt -= 1;
                end -= 1;
            } else {
                i += 1;
            }
        }
        self.cnt = cnt;
    }

    /// Bounded form of `add_with_node`: the first pass is read-only and the
    /// capacity failure is atomic. The public wrapper retries after a grower
    /// replaces the array.
    fn add_with_flags_bounded(
        &mut self,
        base: u64,
        size: u64,
        nid: i32,
        flags: u32,
    ) -> Result<(), MemblockError> {
        if size == 0 {
            return Ok(()); // memblock.c:620-621
        }
        let size = Self::cap_size(base, size);
        if size == 0 {
            return Ok(());
        }
        let end = base.wrapping_add(size);
        if self.cnt == 0 {
            // memblock_add_range's empty-array special case assigns the
            // total rather than adding to a potentially stale old value.
            self.regions_mut()[0] = Region::with_node(base, size, flags, nid);
            self.cnt = 1;
            self.total_size = size;
            return Ok(());
        }
        let nr_new = self.add_range_pass(base, end, nid, flags, false);
        if nr_new == 0 {
            return Ok(());
        }
        if self.cnt + nr_new > self.max() {
            return Err(MemblockError::NoRoom);
        }
        let inserted = self.add_range_pass(base, end, nid, flags, true);
        debug_assert_eq!(inserted, nr_new);
        self.merge_compatible();
        Ok(())
    }

    /// Excise a range, growing the array before isolation when the pinned
    /// `cnt + 2` reserve cannot be satisfied. The bounded pass is retried only
    /// after the grower has published a larger array.
    pub fn remove(&mut self, base: u64, size: u64) -> Result<(), MemblockError> {
        let list = core::ptr::addr_of_mut!(*self);
        // SAFETY: same raw-pointer provenance and short-reborrow discipline as
        // `add_with_flags`; no reference is retained across the grower.
        unsafe { remove_range_raw(list, base, size) }
    }

    /// Isolate `[base, base + size)` into disjoint regions and return the
    /// first included and first excluded region indices. This is the shared
    /// `memblock_isolate_range` operation used by both removal and node
    /// reassignment (memblock.c:812-870). Boundary-crossing regions are split
    /// at the requested boundaries; the capacity precheck happens before any
    /// mutation, making a `NoRoom` retry atomic.
    fn isolate_bounded(&mut self, base: u64, size: u64) -> Result<(usize, usize), MemblockError> {
        if size == 0 || self.cnt == 0 {
            return Ok((0, 0));
        }
        let size = Self::cap_size(base, size);
        if size == 0 {
            return Ok((0, 0));
        }
        // memblock_isolate_range reserves room for two fragments before it
        // changes any region. This makes a capacity failure retry-atomic.
        if self.cnt + 2 > self.max() {
            return Err(MemblockError::NoRoom);
        }
        let end = base.wrapping_add(size);
        let mut idx: i64 = 0;
        let mut start_rgn: i64 = 0;
        let mut end_rgn: i64 = 0;
        while idx >= 0 && (idx as usize) < self.cnt {
            let rgn = self.get(idx as usize).expect("region index within list");
            let rbase = rgn.base;
            let rend = rgn.end();
            if rbase >= end {
                break;
            }
            if rend <= base {
                idx += 1;
                continue;
            }
            if rbase < base {
                {
                    let regions = self.regions_mut();
                    regions[idx as usize].base = base;
                    regions[idx as usize].size = rend - base;
                }
                self.total_size = self.total_size.wrapping_sub(base - rbase);
                self.insert_region(idx as usize, rbase, base - rbase, rgn.flags, rgn.nid);
                idx += 1;
            } else if rend > end {
                {
                    let regions = self.regions_mut();
                    regions[idx as usize].base = end;
                    regions[idx as usize].size = rend - end;
                }
                self.total_size = self.total_size.wrapping_sub(end - rbase);
                self.insert_region(idx as usize, rbase, end - rbase, rgn.flags, rgn.nid);
                // Re-process the bottom half, as the pinned idx-- loop does.
            } else {
                if end_rgn == 0 {
                    start_rgn = idx;
                }
                end_rgn = idx + 1;
                idx += 1;
            }
        }
        Ok((start_rgn as usize, end_rgn as usize))
    }

    /// Excise the isolated span in descending order, mirroring
    /// `memblock_remove_range` (memblock.c:872-885). The two-phase in-place
    /// port avoids the former split-clobber defect. Empty-array reset preserves
    /// the pinned `MAX_NUMNODES` identity; incremental `total_size` semantics,
    /// including the partial-trim discrepancy, are retained.
    fn remove_bounded(&mut self, base: u64, size: u64) -> Result<(), MemblockError> {
        let (start_rgn, end_rgn) = self.isolate_bounded(base, size)?;
        // Phase 2: remove the recorded span, descending.
        let mut i = end_rgn as i64 - 1;
        while i >= start_rgn as i64 {
            self.remove_region_at(i as usize);
            i -= 1;
        }
        Ok(())
    }

    /// Assign `nid` to the regions covered by `[base, base + size)`, splitting
    /// boundary-crossing regions first and merging compatible neighbors after.
    /// This mirrors `memblock_set_node` (memblock.c:1477-1505).
    pub fn set_node(&mut self, base: u64, size: u64, nid: i32) -> Result<(), MemblockError> {
        let list = core::ptr::addr_of_mut!(*self);
        // SAFETY: same raw-pointer provenance and short-reborrow discipline as
        // `add_with_node`; no reference is retained across the grower.
        unsafe { set_node_range_raw(list, base, size, nid) }
    }

    fn set_node_bounded(&mut self, base: u64, size: u64, nid: i32) -> Result<(), MemblockError> {
        let (start_rgn, end_rgn) = self.isolate_bounded(base, size)?;
        for index in start_rgn..end_rgn {
            self.regions_mut()[index].nid = nid;
        }
        self.merge_compatible_range(start_rgn, end_rgn);
        Ok(())
    }

    /// `memblock_trim_memory` (memblock.c:2157-2180): round each memory
    /// region's start up and its end down to `align`, removing regions that
    /// become empty.  The pinned routine changes a nonempty region's base
    /// and size **without** updating `total_size`; that observable accounting
    /// quirk is intentional here.  Whole-region removal uses
    /// `memblock_remove_region`, which does subtract the current region size.
    ///
    /// `align` is the alignment argument of the pinned routine and must be a
    /// nonzero power of two.  The x86 ingestion caller supplies `PAGE_SIZE`.
    pub fn trim_memory(&mut self, align: u64) {
        assert!(
            align.is_power_of_two(),
            "memblock alignment must be nonzero and a power of two"
        );
        let mask = align - 1;
        let mut idx = 0usize;
        while idx < self.cnt {
            let region = self.get(idx).expect("region index within list");
            let orig_start = region.base;
            let orig_end = region.end();
            let start = orig_start.wrapping_add(mask) & !mask;
            let end = orig_end & !mask;
            if start == orig_start && end == orig_end {
                idx += 1;
                continue;
            }
            if start < end {
                {
                    let regions = self.regions_mut();
                    regions[idx].base = start;
                    regions[idx].size = end - start;
                }
                // Deliberately no total_size update: memblock.c:2171-2173.
                idx += 1;
            } else {
                self.remove_region_at(idx);
                // The next region has shifted into idx; do not skip it.
            }
        }
    }

    /// Pages lying in BOTH this list and `other` — `Σ` over the pairwise
    /// intersections of `PFN_DOWN(i_end) - PFN_UP(i_start)`. Used for the
    /// "Memory:" line's `reserved` figure: `pages(reserved ∩ memory)` is
    /// the pre-buddy model of `physpages - totalram_pages` (design note
    /// §3.5). Both lists are sorted+disjoint, so a merge scan suffices.
    pub fn intersect_page_count(&self, other: &RegionList) -> u64 {
        let mut total = 0u64;
        let mut i = 0;
        let mut j = 0;
        while i < self.cnt && j < other.cnt {
            let a = self.get(i).expect("region index within list");
            let a_end = a.end();
            let b = other.get(j).expect("region index within list");
            let b_end = b.end();
            let s = max(a.base, b.base);
            let e = min(a_end, b_end);
            if s < e {
                total = total.wrapping_add(pfn_down(e).saturating_sub(pfn_up(s)));
            }
            // advance whichever region ends first
            if a_end <= b_end {
                i += 1;
            } else {
                j += 1;
            }
        }
        total
    }
}

/// Retry a bounded add after the installed grower publishes more capacity.
/// No reference to `list` is live when the callback runs: the bounded call and
/// its result are complete before the raw grower invocation.
pub(crate) unsafe fn add_range_raw(
    list: *mut RegionList,
    base: u64,
    size: u64,
    nid: i32,
    flags: u32,
) -> Result<(), MemblockError> {
    if size == 0 {
        return Ok(());
    }
    let size = RegionList::cap_size(base, size);
    if size == 0 {
        return Ok(());
    }
    loop {
        let result = unsafe { (*list).add_with_flags_bounded(base, size, nid, flags) };
        match result {
            Ok(()) => return Ok(()),
            Err(MemblockError::NoRoom) => {
                let grower = unsafe { (*list).grower };
                let Some(function) = grower.function else {
                    return Err(MemblockError::NoRoom);
                };
                let old_max = unsafe { (*list).max() };
                unsafe { function(grower.context, list, base, size) }?;
                if unsafe { (*list).max() } <= old_max {
                    return Err(MemblockError::NoRoom);
                }
            }
            Err(error) => return Err(error),
        }
    }
}

/// Retry a bounded removal after growth. The `cnt + 2` precheck in the bounded
/// pass ensures that a `NoRoom` result has not changed any region or accounting.
pub(crate) unsafe fn remove_range_raw(
    list: *mut RegionList,
    base: u64,
    size: u64,
) -> Result<(), MemblockError> {
    if size == 0 || unsafe { (*list).cnt } == 0 {
        return Ok(());
    }
    let size = RegionList::cap_size(base, size);
    if size == 0 {
        return Ok(());
    }
    loop {
        let result = unsafe { (*list).remove_bounded(base, size) };
        match result {
            Ok(()) => return Ok(()),
            Err(MemblockError::NoRoom) => {
                let grower = unsafe { (*list).grower };
                let Some(function) = grower.function else {
                    return Err(MemblockError::NoRoom);
                };
                let old_max = unsafe { (*list).max() };
                unsafe { function(grower.context, list, base, size) }?;
                if unsafe { (*list).max() } <= old_max {
                    return Err(MemblockError::NoRoom);
                }
            }
            Err(error) => return Err(error),
        }
    }
}

/// Retry a bounded node assignment after growth. Isolation is retried from the
/// original range, so a capacity failure cannot leave a partially relabelled
/// list; the grower receives the same pending range as the pinned operation.
pub(crate) unsafe fn set_node_range_raw(
    list: *mut RegionList,
    base: u64,
    size: u64,
    nid: i32,
) -> Result<(), MemblockError> {
    if size == 0 || unsafe { (*list).cnt } == 0 {
        return Ok(());
    }
    let size = RegionList::cap_size(base, size);
    if size == 0 {
        return Ok(());
    }
    loop {
        let result = unsafe { (*list).set_node_bounded(base, size, nid) };
        match result {
            Ok(()) => return Ok(()),
            Err(MemblockError::NoRoom) => {
                let grower = unsafe { (*list).grower };
                let Some(function) = grower.function else {
                    return Err(MemblockError::NoRoom);
                };
                let old_max = unsafe { (*list).max() };
                unsafe { function(grower.context, list, base, size) }?;
                if unsafe { (*list).max() } <= old_max {
                    return Err(MemblockError::NoRoom);
                }
            }
            Err(error) => return Err(error),
        }
    }
}

impl Default for RegionList {
    fn default() -> Self {
        Self::new()
    }
}
