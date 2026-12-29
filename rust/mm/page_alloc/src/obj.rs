// SPDX-License-Identifier: GPL-2.0-only
//! F.3a: the `struct page` object mirror (include/linux/mm_types.h +
//! include/linux/page-flags.h + include/linux/page-flags-layout.h +
//! include/linux/mm.h — frozen tree v7.3.9 `d88db0afbbce`).
//!
//! LAYOUT PINS (2026-12-18): extracted from DWARF of a reference-.config
//! kernel build (`/home/jeremy/ferrinux-ref/builds/btf-
//! 20261218T135138Z` — the pinned defconfig + DEBUG_INFO; gdb
//! `ptype /o`):
//!
//! ```text
//! struct page: 64 bytes (CONFIG_HAVE_ALIGNED_STRUCT_PAGE →
//!   __aligned(2 * sizeof(long)))
//!   flags         @ 0  (8)  — memdesc_flags_t { unsigned long f }
//!   union         @ 8  (40) — the five-word union; the buddy/ListLRU
//!     lru/buddy_list/pcp_list next @ 8, prev @ 16
//!     mapping                @ 24
//!     __folio_index/share    @ 32
//!     private                @ 40  (page_private: the buddy order)
//!   page_type/_mapcount @ 48 (4)
//!   _refcount           @ 52 (4)
//!   (tail padding to the 16-byte alignment: 8 bytes @ 56)
//! ```
//!
//! FLAGS ENCODING (page-flags-layout.h + mmzone.h:1249-1300, the
//! reference config: SPARSEMEM_VMEMMAP → SECTIONS_WIDTH 0; NUMA=y
//! NODES_SHIFT 6 → NODES_WIDTH 6; MAX_NR_ZONES 4 → ZONES_WIDTH 2;
//! LRU_GEN/LRU_REFS/KASAN_TAG/LAST_CPUPID widths 0; NR_PAGEFLAGS 22):
//!
//! ```text
//! | NODE 58..63 | ZONE 56..57 |     free     | FLAGS 0..21 |
//! ZONES_PGSHIFT 56, ZONES_MASK 3; NODES_PGSHIFT 58, NODES_MASK 63;
//! ZONEID_PGSHIFT 56, ZONEID_MASK 0xff (mm.h:2447-2450 page_zone_id).
//! ```
//!
//! PGTY PAGETYPES (page-flags.h:900-912): PGTY_buddy 0xf0 →
//! page_type 0xf0000000; UINT_MAX = no type; mapcount −1 == UINT_MAX
//! (init). PAGE_FLAGS_CHECK_AT_PREP = (1 << NR_PAGEFLAGS) - 1
//! (HWPOISON unset, LRU widths 0 — page-flags.h:1186-1187).
//!
//! # Recorded reductions (AGENTS.md functional-first, F.2 discipline)
//!
//! - Boot-only flag operations retain their exclusive-access reduction.
//!   All consistency CHECKS stay live as fail-loud [`ObjError`] results
//!   (the C VM_BUG_ON_PAGE colliders, e.g. `__SetPageBuddy` over a
//!   non-empty page_type).  The two union words reused by SLUB are
//!   `AtomicU64`, `page_type` is `AtomicU32`, and the signed `ref_count`
//!   is `AtomicI32`, so shared readers and writers use the pin's relaxed
//!   atomic operations without changing the C layout.  The refcount
//!   add/sub/freeze primitives are implemented here; allocator caller
//!   integration is verified separately from the representation checks.
//! - The buddy_list link slots store IDENTITY ADDRESSES (u64) exactly
//!   as C stores the `struct list_head *`: page-to-page links hold
//!   `memmap_base + pfn * 64` and head links hold the zone object's
//!   own address — see [`crate::objfree`] for the slot resolution.

use core::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};

/// mm_types.h struct page size under the reference config (the DWARF
/// pin above).
pub const PAGE_OBJ_SIZE: usize = 64;

/// page-flags.h enum pageflags (the pinned member positions;
/// NR_PAGEFLAGS 22 from the reference bounds.h).
pub const PG_LOCKED: u64 = 1 << 0;
pub const PG_ERROR: u64 = 1 << 1;
pub const PG_REFERENCED: u64 = 1 << 2;
pub const PG_UPTODATE: u64 = 1 << 3;
pub const PG_DIRTY: u64 = 1 << 4;
pub const PG_LRU: u64 = 1 << 5;
pub const PG_HEAD: u64 = 1 << 6;
pub const PG_RESERVED: u64 = 1 << 13;

/// page-flags.h:1186-1187 PAGE_FLAGS_CHECK_AT_PREP under the reference
/// config: `(PAGEFLAGS_MASK & ~__PG_HWPOISON) | LRU_GEN_MASK |
/// LRU_REFS_MASK` with NR_PAGEFLAGS 22, MEMORY_FAILURE unset, LRU_GEN/
/// LRU_REFS widths 0 → the full 22-bit flags mask.
pub const PAGE_FLAGS_CHECK_AT_PREP: u64 = (1 << 22) - 1;

/// mmzone.h:1249-1291 (the flags bit positions — the pin above).
pub const ZONES_PGSHIFT: u32 = 56;
pub const ZONES_MASK: u64 = 3;
pub const NODES_PGSHIFT: u32 = 58;
pub const NODES_MASK: u64 = 63;
pub const ZONEID_PGSHIFT: u32 = 56;
pub const ZONEID_MASK: u64 = 0xff;

/// page-flags.h:903 PGTY_buddy (<<24 into page_type) and the no-type
/// value (UINT_MAX — identical to the mapcount −1 init).
pub const PGTY_BUDDY: u32 = 0xf0 << 24;
/// page-flags.h:908 PGTY_slab — the `page_slab()` membership tag
/// (mm/slab.h:172-182 checks `page_type >> 24` before the cast;
/// the B4a slab-metadata carrier, docs/design/backing-owned-pages.md
/// §7).
pub const PGTY_SLAB: u32 = 0xf5 << 24;
pub const PAGE_TYPE_NONE: u32 = u32::MAX;

/// gfp_types.h ___GFP_COMP (1 << 18) — the SLUB caches'
/// `s->allocflags` base (slub.c:8149 `s->allocflags = __GFP_COMP`;
/// slub.c:3348 "0 /* __GFP_COMP is implied */" on the nolock leg).
/// Duplicated from slub's [`gfp`] mirror of the same frozen enum:
/// the BUDDY consumes the bit at the `prep_new_page` compound leg
/// (page_alloc.c:1896-1903) and may not depend on slub.
pub const GFP_COMP: u32 = 1 << 18;

/// list.h LIST_POISON1/2 (the list_del poison values).
pub const LIST_POISON1: u64 = 0x100;
pub const LIST_POISON2: u64 = 0x122;

/// poison.h:34 `TAIL_MAPPING` (0x400 + POISON_POINTER_DELTA; the
/// delta is 0 under the x86-64 reference config — the LIST_POISON
/// pins above carry the same delta). Written to tail `mapping` by
/// `prep_compound_tail` (mm/internal.h:828).
pub const TAIL_MAPPING: u64 = 0x400;

/// The `struct page` mirror (the DWARF layout pin at the module head).
/// The union words are named for the BUDDY usage (buddy_list next/prev,
/// the folio `private` = page_private/buddy order); the other union
/// usages alias the same slots.
#[repr(C, align(16))]
#[derive(Debug)]
pub struct PageObj {
    /// memdesc_flags_t flags (the f word).
    pub flags: u64,
    /// union word 0: list_head.next (lru/buddy_list/pcp_list).
    pub next: u64,
    /// union word 1: list_head.prev.
    pub prev: u64,
    /// union word 2: mapping.
    pub mapping: u64,
    /// union word 3: __folio_index / share.  SLUB reuses this word as
    /// its freelist head, so it is an atomic word in the Rust mirror.
    pub index: AtomicU64,
    /// union word 4: private (page_private — the buddy order; the
    /// trylock_free_pages llist order is the same slot).  SLUB reuses
    /// this word as its counters, so it is atomic as well.
    pub private: AtomicU64,
    /// union { unsigned int page_type; atomic_t _mapcount; }.  The SLUB
    /// membership read is racy in the pin, so this word is atomic here too.
    pub page_type: AtomicU32,
    /// atomic_t _refcount (a signed int).  The word is atomic so shared
    /// readers and writers have the pin's relaxed atomic semantics without
    /// changing its offset or width.
    pub ref_count: AtomicI32,
    /// The alignment padding (mm_types.h _struct_page_alignment).
    pub _pad: u64,
}

impl Default for PageObj {
    fn default() -> Self {
        Self {
            flags: 0,
            next: 0,
            prev: 0,
            mapping: 0,
            index: AtomicU64::new(0),
            private: AtomicU64::new(0),
            page_type: AtomicU32::new(0),
            ref_count: AtomicI32::new(0),
            _pad: 0,
        }
    }
}

/// The fail-loud violation carriers (the C VM_BUG_ON_PAGE colliders kept
/// LIVE per the F.2 reduction discipline).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjError {
    /// `__SetPageBuddy` over a page_type that is neither already-buddy
    /// nor PAGE_TYPE_NONE (page-flags.h FOLIO_TYPE_OPS VM_BUG_ON_FOLIO).
    SetBuddyCollision,
    /// `__ClearPageBuddy` on a non-buddy, non-NONE page_type
    /// (FOLIO_TYPE_OPS VM_BUG_ON_FOLIO).
    ClearBuddyCollision,
    /// A pfn outside the memmap arena reached a page operation
    /// (the C would compute an out-of-section vmemmap address — the
    /// validity argument bounds it: every buddy read stays inside the
    /// section of the freed block, SECTION 2 MiB > MAX_PAGE block 4 MiB
    /// … 128 MiB section > 4 MiB block — recorded).
    PfnOutOfRange { pfn: u64 },
    /// `VM_WARN_ON_ONCE(!PageReserved)` (free_reserved_pages,
    /// page_alloc.c:6551) — releasing a non-reserved page (a double
    /// free of the reserved pool) fails loud.
    NotReserved { pfn: u64 },
    /// `set_page_refcounted` on a compound tail page.
    RefCountedOnTail,
    /// `set_page_refcounted` on a page that already has references.
    RefCountAlreadyNonzero(i32),
    /// `put_page_testzero` on a page with no reference to drop.
    RefCountUnderflow,
    /// `page_ref_unfreeze` with a nonzero current count or a zero count.
    RefCountUnfreeze { current: i32, count: i32 },
}

impl PageObj {
    /// `page_zonenum` (mmzone.h:1285-1294).
    #[inline]
    pub fn zonenum(&self) -> u64 {
        (self.flags >> ZONES_PGSHIFT) & ZONES_MASK
    }

    /// `page_zone_id` (mm.h:2447-2450) — the buddy zone-identity check.
    #[inline]
    pub fn zone_id(&self) -> u64 {
        (self.flags >> ZONEID_PGSHIFT) & ZONEID_MASK
    }

    /// `set_page_zone` (mm.h:2923-2927).
    #[inline]
    pub fn set_zone(&mut self, zone: u64) {
        self.flags &= !(ZONES_MASK << ZONES_PGSHIFT);
        self.flags |= (zone & ZONES_MASK) << ZONES_PGSHIFT;
    }

    /// `set_page_node` (mm.h:2929-2933).
    #[inline]
    pub fn set_node(&mut self, node: u64) {
        self.flags &= !(NODES_MASK << NODES_PGSHIFT);
        self.flags |= (node & NODES_MASK) << NODES_PGSHIFT;
    }

    /// `set_page_links` (mm.h:2935-2943) — the SECTION_IN_PAGE_FLAGS leg
    /// is dead (SPARSEMEM_VMEMMAP → SECTIONS_WIDTH 0, recorded).
    #[inline]
    pub fn set_links(&mut self, zone: u64, node: u64) {
        self.set_zone(zone);
        self.set_node(node);
    }

    /// `PageReserved` (page-flags.h PAGEFLAG).
    #[inline]
    pub fn is_reserved(&self) -> bool {
        self.flags & PG_RESERVED != 0
    }

    /// `__SetPageReserved` — the boot path uses the non-atomic variant
    /// (memblock.c:2410-2412 comment: "no need for atomic set_bit").
    #[inline]
    pub fn set_reserved(&mut self) {
        self.flags |= PG_RESERVED;
    }

    /// `__ClearPageReserved` (`__free_pages_core`, page_alloc.c:1645).
    #[inline]
    pub fn clear_reserved(&mut self) {
        self.flags &= !PG_RESERVED;
    }

    /// `PageHead` (bit 6 — the tail detection reads bit 0 of the union
    /// first word; not exercised in the boot slice).
    #[inline]
    pub fn is_head(&self) -> bool {
        self.flags & PG_HEAD != 0
    }

    /// `PageTail`: the low compound-info bit in the model's `next` slot.
    #[inline]
    pub fn is_tail(&self) -> bool {
        self.next & 1 != 0
    }

    /// `page_private` (mm.h — the compound_info-guarded read reduces to
    /// the plain word here: no compound pages in the boot slice, the
    /// guard leg recorded).
    #[inline]
    pub fn page_private(&self) -> u64 {
        self.private.load(Ordering::Relaxed)
    }

    /// `set_page_private`.
    #[inline]
    pub fn set_page_private(&mut self, v: u64) {
        self.private.store(v, Ordering::Relaxed);
    }

    /// Atomic `page_type` read, matching the pin's racy membership observation.
    #[inline]
    pub fn page_type(&self) -> u32 {
        self.page_type.load(Ordering::Relaxed)
    }

    /// Atomic `page_type` store.  Lifecycle ownership and reclamation remain
    /// caller responsibilities; this operation only makes the word access safe.
    #[inline]
    pub fn set_page_type(&self, value: u32) {
        self.page_type.store(value, Ordering::Release);
    }

    /// `PageBuddy` (page-flags.h PAGE_TYPE_OPS(Buddy, buddy, buddy)).
    #[inline]
    pub fn is_buddy(&self) -> bool {
        self.page_type() >> 24 == PGTY_BUDDY >> 24
    }

    /// `__SetPageBuddy` (PAGE_TYPE_OPS): already-buddy is a no-op; a
    /// non-NONE page_type is the VM_BUG collider (LIVE — fail loud).
    #[inline]
    pub fn set_buddy(&mut self) -> Result<(), ObjError> {
        if self.is_buddy() {
            return Ok(());
        }
        if self.page_type() != PAGE_TYPE_NONE {
            return Err(ObjError::SetBuddyCollision);
        }
        self.set_page_type(PGTY_BUDDY);
        Ok(())
    }

    /// `__ClearPageBuddy` (NONE is a no-op; a foreign type is the
    /// VM_BUG collider — LIVE).
    #[inline]
    pub fn clear_buddy(&mut self) -> Result<(), ObjError> {
        if self.page_type() == PAGE_TYPE_NONE {
            return Ok(());
        }
        if !self.is_buddy() {
            return Err(ObjError::ClearBuddyCollision);
        }
        self.set_page_type(PAGE_TYPE_NONE);
        Ok(())
    }

    /// `set_buddy_order` (page_alloc.c:727-731): the private order + the
    /// buddy type.
    #[inline]
    pub fn set_buddy_order(&mut self, order: u64) -> Result<(), ObjError> {
        self.set_page_private(order);
        self.set_buddy()
    }

    /// `buddy_order` (page_alloc.h:110-115 — the caller checked
    /// PageBuddy).
    #[inline]
    pub fn buddy_order(&self) -> u64 {
        self.page_private()
    }

    /// `page_ref_count` (`atomic_read`, relaxed ordering).
    #[inline]
    pub fn ref_count(&self) -> i32 {
        self.ref_count.load(Ordering::Relaxed)
    }

    /// `set_page_count` (`atomic_set`, relaxed ordering).  The atomic word
    /// permits shared access; the caller still owns page lifetime and any
    /// higher-level refcount protocol.
    #[inline]
    pub fn set_ref_count(&self, v: i32) {
        self.ref_count.store(v, Ordering::Relaxed);
    }

    /// `init_page_count` (mm.h: `set_page_count(page, 1)`).
    #[inline]
    pub fn init_ref_count(&self) {
        self.set_ref_count(1);
    }

    /// `set_page_refcounted` (mm/internal.h:691-696): turn a free page
    /// into a single-reference allocation.  Invalid tail/nonzero states
    /// are fail-loud and leave the word unchanged.
    pub fn set_page_refcounted(&self) -> Result<(), ObjError> {
        if self.is_tail() {
            return Err(ObjError::RefCountedOnTail);
        }
        let current = self.ref_count();
        if current != 0 {
            return Err(ObjError::RefCountAlreadyNonzero(current));
        }
        self.set_ref_count(1);
        Ok(())
    }

    /// `page_ref_add` (page_ref.h:136-141).
    pub fn page_ref_add(&self, nr: i32) {
        self.ref_count.fetch_add(nr, Ordering::Relaxed);
    }

    /// `page_ref_sub` (page_ref.h:148-153).
    pub fn page_ref_sub(&self, nr: i32) {
        self.ref_count.fetch_sub(nr, Ordering::Relaxed);
    }

    /// `page_ref_inc` (page_ref.h:169-174).
    pub fn page_ref_inc(&self) {
        self.page_ref_add(1);
    }

    /// `page_ref_dec` (page_ref.h:181-186).
    pub fn page_ref_dec(&self) {
        self.page_ref_sub(1);
    }

    // Documentation/atomic_t.txt:162-178. Value-returning atomic RMWs
    // without a suffix are fully ordered on success, including the last
    // reference in ___free_pages. A failed conditional RMW is unordered.
    /// `page_ref_sub_and_test` (page_ref.h:193-200).
    pub fn page_ref_sub_and_test(&self, nr: i32) -> bool {
        self.ref_count
            .fetch_sub(nr, Ordering::SeqCst)
            .wrapping_sub(nr)
            == 0
    }

    /// `page_ref_inc_return` (page_ref.h:207-214).
    pub fn page_ref_inc_return(&self) -> i32 {
        self.ref_count
            .fetch_add(1, Ordering::SeqCst)
            .wrapping_add(1)
    }

    /// `page_ref_dec_and_test` (page_ref.h:221-228).
    pub fn page_ref_dec_and_test(&self) -> bool {
        self.page_ref_sub_and_test(1)
    }

    /// `page_ref_dec_return` (page_ref.h:235-242).
    pub fn page_ref_dec_return(&self) -> i32 {
        self.ref_count
            .fetch_sub(1, Ordering::SeqCst)
            .wrapping_sub(1)
    }

    /// `page_ref_add_unless_zero` (page_ref.h:249-256).  A zero page is
    /// not resurrected; contention retries with the observed value.
    pub fn page_ref_add_unless_zero(&self, nr: i32) -> bool {
        let mut current = self.ref_count.load(Ordering::Relaxed);
        loop {
            if current == 0 {
                return false;
            }
            match self.ref_count.compare_exchange_weak(
                current,
                current.wrapping_add(nr),
                Ordering::SeqCst,
                Ordering::Relaxed,
            ) {
                Ok(_) => return true,
                Err(actual) => current = actual,
            }
        }
    }

    /// `get_page_unless_zero` (mm.h:1865-1868).
    pub fn get_page_unless_zero(&self) -> bool {
        self.page_ref_add_unless_zero(1)
    }

    /// `put_page_testzero` (mm.h:1848-1852).  The zero check is the
    /// pinned VM_BUG precondition; the decrement itself is atomic.
    pub fn put_page_testzero(&self) -> Result<bool, ObjError> {
        if self.ref_count() == 0 {
            return Err(ObjError::RefCountUnderflow);
        }
        Ok(self.page_ref_dec_and_test())
    }

    /// `page_ref_freeze` (page_ref.h:284-291).
    pub fn page_ref_freeze(&self, count: i32) -> bool {
        self.ref_count
            .compare_exchange(count, 0, Ordering::SeqCst, Ordering::Relaxed)
            .is_ok()
    }

    /// `page_ref_unfreeze` (page_ref.h:298-305), including both VM_BUG
    /// preconditions and the release store.
    pub fn page_ref_unfreeze(&self, count: i32) -> Result<(), ObjError> {
        let current = self.ref_count();
        if current != 0 || count == 0 {
            return Err(ObjError::RefCountUnfreeze { current, count });
        }
        self.ref_count.store(count, Ordering::Release);
        Ok(())
    }

    /// `page_mapcount_reset` / the `__free_pages_prepare` type reset
    /// (page_alloc.c:1418-1421): a typed page resets to UINT_MAX.
    #[inline]
    pub fn reset_mapcount(&self) {
        self.set_page_type(PAGE_TYPE_NONE);
    }

    /// `__init_single_page` (mm_init.c:595-613): zero the metadata
    /// (mm_zero_struct_page — the full 64 bytes under the reference
    /// alignment), set the links, refcount 1, mapcount −1 (UINT_MAX),
    /// the last_cpupid legs are width-0 (dead), and
    /// `INIT_LIST_HEAD(&page->lru)` — the self-link over the union
    /// words 0/1 (WANT_PAGE_VIRTUAL unset on x86-64, recorded).
    ///
    /// `self_addr` is the C `&page->lru` FIELD address (identity
    /// `memmap_base + pfn * 64 + 8` — INIT_LIST_HEAD self-links the
    /// field, not the page base).
    pub fn init_single_page(&mut self, pfn: u64, zone: u64, nid: u64, self_addr: u64) {
        *self = PageObj::default();
        self.set_links(zone, nid);
        self.init_ref_count();
        self.set_page_type(PAGE_TYPE_NONE);
        self.next = self_addr;
        self.prev = self_addr;
        let _ = pfn; // the SECTION_IN_PAGE_FLAGS leg is dead (VMEMMAP).
    }

    /// `__free_pages_prepare`'s flag effects (page_alloc.c:1427-1434,
    /// the non-debug path): the last_cpupid reset is width-0 (dead),
    /// `flags &= ~PAGE_FLAGS_CHECK_AT_PREP`, `private = 0`. (The
    /// page_type reset is the separate `page_has_type` leg —
    /// [`PageObj::reset_mapcount`].)
    pub fn prep_free_flags(&mut self) {
        self.flags &= !PAGE_FLAGS_CHECK_AT_PREP;
        self.private.store(0, Ordering::Relaxed);
    }
}

/// The C-layout pin (compile-time).
const _: () = {
    assert!(core::mem::size_of::<PageObj>() == PAGE_OBJ_SIZE);
    assert!(core::mem::align_of::<PageObj>() == 16);
    assert!(core::mem::offset_of!(PageObj, flags) == 0);
    assert!(core::mem::offset_of!(PageObj, next) == 8);
    assert!(core::mem::offset_of!(PageObj, prev) == 16);
    assert!(core::mem::offset_of!(PageObj, mapping) == 24);
    assert!(core::mem::offset_of!(PageObj, index) == 32);
    assert!(core::mem::offset_of!(PageObj, private) == 40);
    assert!(core::mem::offset_of!(PageObj, page_type) == 48);
    assert!(core::mem::offset_of!(PageObj, ref_count) == 52);
};
