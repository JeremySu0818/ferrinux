// SPDX-License-Identifier: GPL-2.0-only
//! Region-list model — a faithful subset of the baseline `memblock`
//! region machinery (`mm/memblock.c`, frozen tree v7.3.9
//! `d88db0afbbce`).
//!
//! # What is mirrored (with citations)
//!
//! - [`RegionList::add`] mirrors `memblock_add_range` (memblock.c:610-714):
//!   the new range is merged into the sorted list so overlaps never modify
//!   pre-existing regions' coverage and the list stays *minimal* (all
//!   neighbouring compatible regions merged — `memblock_merge_regions`,
//!   memblock.c:535-562, merges when `this->base + this->size ==
//!   next->base` and node/flags match). The baseline reaches that state by
//!   splitting the new range around existing regions and inserting only the
//!   gap portions; this crate reaches the *identical* final list by
//!   inserting the range at its sorted position and running a union-merge
//!   pass. Both compute the union of the pre-existing coverage and the new
//!   range as a sorted, disjoint, minimal list — the union is unique, so the
//!   two algorithms are observationally equivalent (verified by the crafted
//!   overlap/bridge/span tests in `tests/memblock_tests.rs`). The
//!   baseline's internal temporary peak of `2*cnt+1` regions (its
//!   direct-insert room test, memblock.c:642-643) is an artifact of its
//!   fixed-array resize protocol, not of the observable result.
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
//! - **No array resize/doubling.** The baseline's fixed region array grows
//!   via `memblock_double_array` (memblock.c:429+, bounded by
//!   `current_limit`). This crate uses a caller-sized fixed array
//!   ([`MEMBLOCK_MAX_REGIONS`]) and returns [`MemblockError::NoRoom`] on
//!   overflow instead of resizing. The slice's flows never approach the
//!   bound; a future unit that needs unbounded growth must revisit.
//! - **No NUMA node assignment.** Every region is single-node (the baseline
//!   passes `MAX_NUMNODES`/`NUMA_NO_NODE`); `memblock_set_region_node` /
//!   `memblock_get_region_node` (memblock.c:377,589,629) are not mirrored.
//!   The q35/-smp 4 fixed harness presents ONE node (single-node reduction,
//!   design note §4 M-B.5c); multi-node is unverified.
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

/// Page shift for x86_64 (include/asm-generic/page_types.h /
/// arch/x86: PAGE_SHIFT = 12). The `K()` macro of the "Memory:" line is
/// `x << (PAGE_SHIFT - 10)` = `x << 2` (mm/internal.h:747).
pub const PAGE_SHIFT: u32 = 12;
pub const PAGE_SIZE: u64 = 1 << PAGE_SHIFT;

/// Fixed region-array capacity. Chosen to match the baseline's bootstrap
/// `INIT_MEMBLOCK_REGIONS` (128) order of magnitude; the slice's flows use
/// far fewer. Overflow is [`MemblockError::NoRoom`] (no resize — recorded
/// out-of-slice above).
pub const MEMBLOCK_MAX_REGIONS: usize = 128;

/// `enum memblock_flags` values used by the reserved-region accounting.
/// Keep the bit values identical to include/linux/memblock.h.
pub const MEMBLOCK_NONE: u32 = 0x00;
pub const MEMBLOCK_RSRV_NOINIT: u32 = 0x10;
pub const MEMBLOCK_RSRV_KERN: u32 = 0x20;
pub const MEMBLOCK_RSRV_HUGETLB: u32 = 0x80;

/// `MEMBLOCK_ALLOC_ANYWHERE` (`~(phys_addr_t)0`) for whole-list accounting.
pub const MEMBLOCK_ALLOC_ANYWHERE: u64 = u64::MAX;

/// `PFN_UP(x)` — first page index whose page can contain byte `x`
/// (arch/x86/include/asm/page.h: `#define PFN_UP(x) (((x) + PAGE_SIZE - 1) >> PAGE_SHIFT)`).
#[inline]
pub const fn pfn_up(x: u64) -> u64 {
    (x + PAGE_SIZE - 1) >> PAGE_SHIFT
}

/// `PFN_DOWN(x)` — page index containing byte `x`
/// (`#define PFN_DOWN(x) ((x) >> PAGE_SHIFT)`).
#[inline]
pub const fn pfn_down(x: u64) -> u64 {
    x >> PAGE_SHIFT
}

/// One memblock region `[base, base + size)` — mirror of
/// `struct memblock_region`'s address and flag payload.  Flags are part of
/// region identity: Linux does not merge adjacent regions with different
/// flags, and reserved-kernel accounting depends on them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Region {
    pub base: u64,
    pub size: u64,
    pub flags: u32,
}

impl Region {
    #[inline]
    pub const fn new(base: u64, size: u64) -> Self {
        Self::with_flags(base, size, MEMBLOCK_NONE)
    }

    #[inline]
    pub const fn with_flags(base: u64, size: u64, flags: u32) -> Self {
        Self { base, size, flags }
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

/// Errors from a region-list mutation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MemblockError {
    /// The fixed region array is full and (recorded out-of-slice) no
    /// resize is performed.
    NoRoom,
}

/// A sorted, disjoint, minimal list of physical-address regions — the
/// mirror of one `struct memblock_type` (`.regions` / `.cnt` / `.total_size`)
/// for the address-payload subset. Two instances model the baseline's
/// `memblock.memory` and `memblock.reserved` (the two types the x86 early
/// flow touches; `memblock.physmem` is x86-32-only, CONFIG_HAVE_MEMBLOCK_PHYS_MAP).
#[derive(Debug)]
pub struct RegionList {
    regions: [Region; MEMBLOCK_MAX_REGIONS],
    cnt: usize,
    /// Incremental `memblock_type.total_size`.  It is deliberately not
    /// recomputed from `regions`: `memblock_trim_memory` changes a region's
    /// base/size without updating this field in the pinned implementation.
    total_size: u64,
}

impl RegionList {
    /// Empty list. `const` so the payload can place instances in `static
    /// mut` bss (the e820 crate's caller-provided-scratch pattern; no heap,
    /// `forbid(unsafe_code)`).
    pub const fn new() -> Self {
        Self {
            regions: [Region::new(0, 0); MEMBLOCK_MAX_REGIONS],
            cnt: 0,
            total_size: 0,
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
            Some(self.regions[i])
        } else {
            None
        }
    }

    /// Iterate the stored regions (in sorted order).
    #[inline]
    pub fn iter(&self) -> core::slice::Iter<'_, Region> {
        self.regions[..self.cnt].iter()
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

    /// Add `[base, base + size)` with `MEMBLOCK_NONE`, mirroring
    /// `memblock_add`/`memblock_add_range` (memblock.c:610-714, 751-759).
    pub fn add(&mut self, base: u64, size: u64) -> Result<(), MemblockError> {
        self.add_with_flags(base, size, MEMBLOCK_NONE)
    }

    /// One read-only (`insert == false`) or mutating (`insert == true`)
    /// pass of `memblock_add_range`'s gap insertion.  The first pass counts
    /// the required regions without changing the list; the second pass uses
    /// the same index transitions as the pinned loop.
    fn add_range_pass(&mut self, obase: u64, end: u64, flags: u32, insert: bool) -> usize {
        let mut base = obase;
        let mut nr_new = 0usize;
        let mut idx = 0usize;
        while idx < self.cnt {
            let region = self.regions[idx];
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
                    self.insert_region(idx, base, rbase - base, flags);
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
                self.insert_region(idx, base, end - base, flags);
            }
        }
        nr_new
    }

    /// Insert one region after the caller's capacity precheck.  Keeping this
    /// operation infallible avoids a partially mutated list on an unexpected
    /// second-pass error; the assertion is an internal invariant, not a
    /// user-visible allocation result.
    fn insert_region(&mut self, idx: usize, base: u64, size: u64, flags: u32) {
        assert!(idx <= self.cnt && self.cnt < MEMBLOCK_MAX_REGIONS);
        self.shift_right(idx);
        self.regions[idx] = Region::with_flags(base, size, flags);
        self.cnt += 1;
        self.total_size = self.total_size.wrapping_add(size);
    }

    /// `memblock_remove_region`: subtract the removed region's current size,
    /// then close the array gap.  Keeping this as one operation is important
    /// after a partial trim, where `total_size` can differ from the region
    /// sum by design.
    fn remove_region_at(&mut self, idx: usize) {
        assert!(idx < self.cnt);
        self.total_size = self.total_size.wrapping_sub(self.regions[idx].size);
        let mut j = idx;
        while j + 1 < self.cnt {
            self.regions[j] = self.regions[j + 1];
            j += 1;
        }
        self.cnt -= 1;
        if self.cnt == 0 {
            self.regions[0] = Region::new(0, 0);
        }
    }

    /// Merge only adjacent regions with identical flags.  The insertion pass
    /// has already removed overlaps, so no union of differently flagged
    /// coverage is permitted here.
    fn merge_compatible(&mut self) {
        let mut i = 0usize;
        while i + 1 < self.cnt {
            let current = self.regions[i];
            let next = self.regions[i + 1];
            if current.end() == next.base && current.flags == next.flags {
                self.regions[i].size = current.size.wrapping_add(next.size);
                let mut j = i + 1;
                while j + 1 < self.cnt {
                    self.regions[j] = self.regions[j + 1];
                    j += 1;
                }
                self.cnt -= 1;
            } else {
                i += 1;
            }
        }
    }

    /// Add a range with explicit memblock flags.  Existing regions keep
    /// their flags and coverage; only uncovered gap portions of the new
    /// range are inserted.  Capacity is checked by a read-only first pass,
    /// making failure atomic without a large temporary region array.
    pub fn add_with_flags(
        &mut self,
        base: u64,
        size: u64,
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
            self.regions[0] = Region::with_flags(base, size, flags);
            self.cnt = 1;
            self.total_size = size;
            return Ok(());
        }
        let nr_new = self.add_range_pass(base, end, flags, false);
        if nr_new == 0 {
            return Ok(());
        }
        if self.cnt + nr_new > MEMBLOCK_MAX_REGIONS {
            return Err(MemblockError::NoRoom);
        }
        let inserted = self.add_range_pass(base, end, flags, true);
        debug_assert_eq!(inserted, nr_new);
        self.merge_compatible();
        Ok(())
    }

    /// Excise `[base, base + size)` — faithful two-phase port of the
    /// baseline `memblock_remove_range` (memblock.c:872-885):
    ///
    /// Phase 1 = `memblock_isolate_range` (memblock.c:812-870): each
    /// region straddling the excision is split at the boundaries — the
    /// from-below branch (:839-847) inserts the lower half at `idx` and
    /// re-processes the upper half (the baseline's `insert_region` +
    /// loop-step flow); the from-above branch (:849-857) inserts the
    /// bottom half at `idx` and RE-PROCESSES the same `idx` (the
    /// baseline's `insert_region(type, idx--, ...)` + loop-step dance),
    /// which lands on the now-contained bottom half (recorded) and then
    /// breaks on the top half (`rbase >= end`, :834-835). Fully-
    /// contained regions are recorded as the `[start_rgn, end_rgn)`
    /// span (:859-863).
    ///
    /// Phase 2 = the descending `memblock_remove_region` loop
    /// (memblock.c:882-883 → :364-379): each removal shifts left
    /// (memmove-left — write slot < read slot, in-place safe by
    /// construction).
    ///
    /// **DEFECT FOUND + FIXED 2026-12-17 by the M-B.7c differential**:
    /// the original single-pass write-index reconstruction CLOBBERED
    /// unread slots when a region split into two fragments and `w`
    /// caught up to `r` (scenario `hard-initrd-in-64k` caught it: three
    /// identical fragments instead of the correct excision result). The
    /// two-phase port is in-place safe by construction (right-shift
    /// insertion in phase 1, left-shift removal in phase 2) and mirrors
    /// the baseline's mechanics.
    ///
    /// Recorded slice simplifications: (a) the empty-list
    /// `WARN_ON(total_size != 0)` corruption check of remove_region
    /// :373-374 is not emitted; the incremental field is retained instead,
    /// including the partial-trim discrepancy described by `trim_memory`;
    /// (b) the empty-array reset of remove_region (:375-378: regions[0]
    /// = {0,0} + node MAX_NUMNODES) is reduced to the address/size/flags
    /// reset needed by the safe representation;
    /// (c) capacity: the baseline pre-reserves room via
    /// `memblock_double_array` (:826-828, array resize recorded
    /// out-of-slice); this port checks `cnt + 1 > MEMBLOCK_MAX_REGIONS`
    /// per split and returns [`MemblockError::NoRoom`] (the add()
    /// NoRoom precedent).
    pub fn remove(&mut self, base: u64, size: u64) -> Result<(), MemblockError> {
        if size == 0 || self.cnt == 0 {
            return Ok(());
        }
        let size = Self::cap_size(base, size);
        if size == 0 {
            return Ok(());
        }
        let end = base.wrapping_add(size);

        // --- phase 1: isolate (memblock_isolate_range port) ---
        let mut idx: i64 = 0;
        let mut start_rgn: i64 = 0; // 0 = unset (baseline: *start_rgn = 0)
        let mut end_rgn: i64 = 0;
        while idx >= 0 && (idx as usize) < self.cnt {
            let rgn = self.regions[idx as usize];
            let rbase = rgn.base;
            let rend = rgn.end();
            if rbase >= end {
                break; // :834-835 (the list is sorted; the rest are beyond)
            }
            if rend <= base {
                idx += 1; // :836-837
                continue;
            }
            if rbase < base {
                // :839-847 — intersects from below.  Reduce the original
                // region to the upper half, then insert the lower half.
                // The two total_size adjustments cancel, as in C.
                if self.cnt + 1 > MEMBLOCK_MAX_REGIONS {
                    return Err(MemblockError::NoRoom);
                }
                self.regions[idx as usize].base = base;
                self.regions[idx as usize].size = rend - base;
                self.total_size = self.total_size.wrapping_sub(base - rbase);
                self.insert_region(idx as usize, rbase, base - rbase, rgn.flags);
                idx += 1; // loop step: re-process the upper half
            } else if rend > end {
                // :849-857 — intersects from above.  Reduce the original
                // region to the top half and insert the bottom half.  The
                // same idx is re-processed because this port has no C
                // for-loop increment hidden in the branch.
                if self.cnt + 1 > MEMBLOCK_MAX_REGIONS {
                    return Err(MemblockError::NoRoom);
                }
                self.regions[idx as usize].base = end;
                self.regions[idx as usize].size = rend - end;
                self.total_size = self.total_size.wrapping_sub(end - rbase);
                self.insert_region(idx as usize, rbase, end - rbase, rgn.flags);
                // idx UNCHANGED: re-process the bottom half (contained).
            } else {
                // :859-863 — fully contained: record the span.  The actual
                // subtraction happens in remove_region_at during phase 2.
                if end_rgn == 0 {
                    start_rgn = idx;
                }
                end_rgn = idx + 1;
                idx += 1;
            }
        }

        // --- phase 2: remove the recorded span, descending (memblock.c:882-883) ---
        let mut i = end_rgn - 1;
        while i >= start_rgn {
            self.remove_region_at(i as usize);
            i -= 1;
        }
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
            let region = self.regions[idx];
            let orig_start = region.base;
            let orig_end = region.end();
            let start = orig_start.wrapping_add(mask) & !mask;
            let end = orig_end & !mask;
            if start == orig_start && end == orig_end {
                idx += 1;
                continue;
            }
            if start < end {
                self.regions[idx].base = start;
                self.regions[idx].size = end - start;
                // Deliberately no total_size update: memblock.c:2171-2173.
                idx += 1;
            } else {
                self.remove_region_at(idx);
                // The next region has shifted into idx; do not skip it.
            }
        }
    }

    /// Shift `regions[at..cnt)` right by one (the
    /// `memblock_insert_region` mechanics, memblock.c:576-592) — makes
    /// room at `at`. Caller checks capacity first.
    fn shift_right(&mut self, at: usize) {
        let mut i = self.cnt;
        while i > at {
            self.regions[i] = self.regions[i - 1];
            i -= 1;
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
            let a = self.regions[i];
            let a_end = a.end();
            let b = other.regions[j];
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

impl Default for RegionList {
    fn default() -> Self {
        Self::new()
    }
}
