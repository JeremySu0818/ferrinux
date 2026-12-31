// SPDX-License-Identifier: GPL-2.0-only
//! BackedObjectPool pins: allocation, write/read through backing,
//! freelist recycling (LIFO head), exhaustion, double-free and
//! pool release to the buddy.

use buddy::{
    zone_spans, BuddyObjModel, MemmapSpan, PageArena, SectionTable, MIGRATE_UNMOVABLE,
    NR_SECTION_ROOTS, PAGES_PER_SECTION, SECTION_MAP_SIZE, ZONE_DMA,
};
use memblock::RegionList;
use slub::cache::KmemCache;
use slub::geometry::KmemCacheOrderObjects;
use slub::gfp;
use slub::pool::BackedObjectPool;
use slub::slab::{object_address, SlabError, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};
use slub::slabmem;

type Model = BuddyObjModel<'static>;
const ZONE_BASE: u64 = 0x3000_0000_0000;
const PMD_ALIGN: u64 = 2 << 20;

/// The page byte window (M-B.22): the slab bytes ARE the buddy page
/// blocks, keyed by address (docs/design/backing-owned-pages.md). The
/// window is leaked zeroed host RAM over the fixture span (the
/// `sparse_backing` caller-pinned pattern) — every pfn this fixture
/// can seed or allocate lands inside it; a miss fail-louds as
/// `SlabError::BackingOutOfRange`.
fn page_window() -> buddy::PageData<'static> {
    buddy::PageData::new(0, Box::leak(vec![0u8; 16 << 20].into_boxed_slice()))
}

fn sparse_backing(memory: &RegionList) -> SectionTable<'static> {
    let max_pfn = memory
        .iter()
        .map(|r| (r.base + r.size) >> 12)
        .max()
        .unwrap_or(0);
    let nsec = max_pfn.div_ceil(PAGES_PER_SECTION).max(1);
    let need = NR_SECTION_ROOTS * 8
        + (nsec as usize + 4) * SECTION_MAP_SIZE as usize
        + (nsec as usize) * 64
        + 65536;
    let mut backing = vec![0u64; need.div_ceil(8) + PMD_ALIGN as usize / 8];
    let raw = backing.as_mut_ptr() as u64;
    let base = (raw + PMD_ALIGN - 1) & !(PMD_ALIGN - 1);
    std::mem::forget(backing);
    let roots = unsafe { core::slice::from_raw_parts_mut(base as *mut u64, NR_SECTION_ROOTS) };
    let memmaps = Box::leak(vec![MemmapSpan::ZERO; 64].into_boxed_slice());
    let mut cursor = base + (NR_SECTION_ROOTS * 8) as u64;
    let mut alloc = move |size: u64, align: u64, _min: u64| -> u64 {
        cursor = (cursor + align - 1) & !(align - 1);
        let a = cursor;
        cursor += size;
        a
    };
    let mut table = SectionTable::new(roots, memmaps);
    table
        .memblocks_present(memory, &mut alloc)
        .expect("memblocks_present");
    table.sparse_init(memory, &mut alloc).expect("sparse_init");
    table
}

fn seeded_model() -> Model {
    let mut memory = RegionList::new();
    memory.add(0, 256 << 20).unwrap();
    let spans = zone_spans(&memory, 0x10000);
    let arena = PageArena::new(sparse_backing(&memory));
    let mut m = BuddyObjModel::new(ZONE_BASE, arena, page_window(), &spans, false);
    m.memmap_init(&memory, 0x10000).unwrap();
    m.memmap_init_reserved_pages(&RegionList::new(), 0x10000)
        .unwrap();
    m
}

fn pool_cache() -> KmemCache {
    let mut c = KmemCache::new_zero();
    c.name = "pool-64";
    c.object_size = 64;
    c.size = 64;
    c.offset = 32;
    c.allocflags = gfp::GFP_COMP;
    c.oo = KmemCacheOrderObjects { x: 16 };
    c.min = c.oo;
    c
}

fn new_pool(model: &mut Model) -> BackedObjectPool {
    // B4a: the pool owns no side table (the record IS the membership
    // index), so every object op takes `&mut model` and the struct is
    // small — no big-stack worker thread any more.
    BackedObjectPool::new(
        model,
        &[ZONE_DMA],
        0,
        &pool_cache(),
        0,
        gfp::GFP_ALLOWED_MASK_BOOT,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .expect("pool")
}

fn list_pfns(m: &Model, order: usize, mt: usize) -> Vec<u64> {
    let mut v = Vec::new();
    m.walk_free_list(ZONE_DMA, order, mt, |pfn| {
        v.push(pfn);
        Ok(())
    })
    .unwrap();
    v
}

#[test]
fn pool_alloc_write_read_recycle() {
    let mut model = seeded_model();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 500)
        .unwrap();
    let mut pool = new_pool(&mut model);
    assert_eq!(pool.base_pfn, 500);
    assert_eq!(pool.objects(&model), 16);
    assert_eq!(pool.free_count(&model), 16);
    assert_eq!(pool.inuse, 0);

    let a = pool.alloc(&mut model).unwrap();
    let b = pool.alloc(&mut model).unwrap();
    let c = pool.alloc(&mut model).unwrap();
    assert_ne!(a, b);
    assert_ne!(b, c);
    assert_eq!(pool.inuse, 3);
    assert!(!pool.is_free(&model, a).unwrap());

    let pat_a: Vec<u8> = (0..64u8).map(|i| 0x10 + i).collect();
    let pat_c: Vec<u8> = (0..64u8).map(|i| 0x90 + i).collect();
    pool.write_object(&mut model, a, &pat_a).unwrap();
    pool.write_object(&mut model, c, &pat_c).unwrap();
    let mut got = [0u8; 64];
    pool.read_object(&model, a, &mut got).unwrap();
    assert_eq!(got.as_slice(), pat_a.as_slice());
    pool.read_object(&model, c, &mut got).unwrap();
    assert_eq!(got.as_slice(), pat_c.as_slice());

    // Free the middle object: the next alloc takes it (LIFO head).
    pool.free(&mut model, b).unwrap();
    assert!(pool.is_free(&model, b).unwrap());
    assert_eq!(pool.alloc(&mut model).unwrap(), b);
    // Double-free detection.
    pool.free(&mut model, b).unwrap();
    assert_eq!(
        pool.free(&mut model, b),
        Err(SlabError::ObjectPoolDoubleFree(b))
    );
    // Foreign address.
    assert_eq!(
        pool.free(&mut model, 0xDEAD_0000),
        Err(SlabError::SlabNotFound(0xDEAD_0000))
    );

    // Release: the buddy page returns and vmstat nets to zero (the
    // two-step parts release — the record's tag drops with the
    // buddy free's page_type reset, the B4a __ClearPageSlab leg).
    let parts = pool.into_parts();
    let parts = parts.free_pool(&mut model).unwrap();
    assert_eq!(parts.inuse, 0);
    assert_eq!(parts.vmstat.unreclaimable_b, 0);
    assert_eq!(list_pfns(&model, 0, MIGRATE_UNMOVABLE as usize), vec![500]);
    assert!(!slabmem::is_slab(&model, 500), "the record tag dropped");
}

#[test]
fn pool_exhaustion_and_failed_new() {
    let mut model = seeded_model();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 501)
        .unwrap();
    let mut pool = new_pool(&mut model);
    let mut addrs = Vec::new();
    for _ in 0..16 {
        addrs.push(pool.alloc(&mut model).unwrap());
    }
    assert_eq!(pool.free_count(&model), 0);
    assert_eq!(pool.alloc(&mut model), Err(SlabError::ObjectPoolExhausted));
    // Freeing one makes room again.
    pool.free(&mut model, addrs[5]).unwrap();
    assert_eq!(pool.alloc(&mut model).unwrap(), addrs[5]);

    // No buddy blocks: pool creation fails with no state retained.
    let mut empty = seeded_model();
    match BackedObjectPool::new(
        &mut empty,
        &[ZONE_DMA],
        0,
        &pool_cache(),
        0,
        gfp::GFP_ALLOWED_MASK_BOOT,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    ) {
        Err(SlabError::SlabAllocationFailed) => {}
        other => panic!("expected SlabAllocationFailed, got {other:?}"),
    }
}

#[test]
fn pool_release_failure_preserves_parts_for_retry() {
    let mut model = seeded_model();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 503)
        .unwrap();
    let mut pool = new_pool(&mut model);
    pool.alloc(&mut model).unwrap();
    let mut parts = pool.into_parts();
    let base = parts.base_pfn;
    let inuse = parts.inuse;
    let unreclaimable = parts.vmstat.unreclaimable_b;

    model.zones[ZONE_DMA].initialized = false;
    assert!(matches!(
        parts.free_pool_mut(&mut model),
        Err(SlabError::Buddy(_))
    ));
    assert_eq!(parts.base_pfn, base);
    assert_eq!(parts.inuse, inuse);
    assert_eq!(parts.vmstat.unreclaimable_b, unreclaimable);
    assert!(slabmem::is_slab(&model, base));

    model.zones[ZONE_DMA].initialized = true;
    parts.free_pool_mut(&mut model).unwrap();
    assert_eq!(parts.base_pfn, 0);
    assert_eq!(parts.inuse, 0);
    assert!(!slabmem::is_slab(&model, base));

    let free_after_release = list_pfns(&model, 0, MIGRATE_UNMOVABLE as usize);
    assert!(parts.free_pool_mut(&mut model).is_err());
    assert_eq!(
        list_pfns(&model, 0, MIGRATE_UNMOVABLE as usize),
        free_after_release
    );
}

#[test]
fn pool_release_rejects_bad_pcp_drain_before_mutation() {
    let mut model = seeded_model();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 505)
        .unwrap();
    let mut pool = new_pool(&mut model);
    pool.alloc(&mut model).unwrap();
    let mut parts = pool.into_parts();
    let base = parts.base_pfn;
    let clean_pcp = model.pcp;

    // The drain starts at the list immediately before the newly freed
    // order-0 slab's list.  Give that list an aligned but unbacked PFN;
    // all accesses in the model remain checked integer lookups.
    let mt = model.get_pfnblock_migratetype(base);
    let mt = if mt >= buddy::MIGRATE_PCPTYPES {
        buddy::MIGRATE_MOVABLE
    } else {
        mt
    };
    let target = mt as usize;
    let nlists = model.pcp.lens.len();
    let bad = (target + nlists - 1) % nlists;
    let bad_order = bad / buddy::MIGRATE_PCPTYPES as usize;
    model.pcp.lens[bad] = 1;
    model.pcp.lists[bad][0] = 0x1_0000_0000;
    model.pcp.count = 1usize << bad_order;
    model.pcp.high = 2;
    model.pcp.high_min = 2;
    model.pcp.high_max = 2;
    model.pcp.batch = 2;
    let injected_pcp = model.pcp;

    let page_state = |m: &Model| {
        let page = m.memmap.page(base).unwrap();
        (
            page.flags,
            page.next,
            page.prev,
            page.mapping,
            page.page_type(),
            page.page_private(),
            page.ref_count(),
        )
    };
    let pcp_state = |p: &buddy::PcpState| {
        (
            p.count,
            p.high,
            p.high_min,
            p.high_max,
            p.batch,
            p.flags,
            p.alloc_factor,
            p.free_count,
            p.lists,
            p.lens,
        )
    };
    let before_page = page_state(&model);
    let before_free_head = parts.free_head;
    let before_inuse = parts.inuse;
    let before_vmstat = (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b);

    assert!(matches!(
        parts.free_pool_mut(&mut model),
        Err(SlabError::Buddy(buddy::BuddyObjError::BadRange {
            pfn: 0x1_0000_0000,
            zone: ZONE_DMA,
        }))
    ));
    assert_eq!(parts.base_pfn, base);
    assert_eq!(parts.free_head, before_free_head);
    assert_eq!(parts.inuse, before_inuse);
    assert_eq!(
        (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b),
        before_vmstat
    );
    assert_eq!(page_state(&model), before_page);
    assert_eq!(pcp_state(&model.pcp), pcp_state(&injected_pcp));
    assert!(slabmem::is_slab(&model, base));

    // Repair only the injected drain state and retry the same owned slab.
    model.pcp = clean_pcp;
    parts.free_pool_mut(&mut model).unwrap();
    assert_eq!(parts.base_pfn, 0);
    assert_eq!(parts.inuse, 0);
    assert!(!slabmem::is_slab(&model, base));
    assert!(list_pfns(&model, 0, MIGRATE_UNMOVABLE as usize).contains(&base));
}

#[test]
fn pool_release_does_not_reject_unvisited_pcp_entry() {
    let mut model = seeded_model();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 506)
        .unwrap();
    let mut pool = new_pool(&mut model);
    pool.alloc(&mut model).unwrap();
    let mut parts = pool.into_parts();
    let base = parts.base_pfn;

    // A batch of one pops only the newly freed order-0 entry.  The bad
    // entry in the following list is not a precondition of this release.
    let mt = model.get_pfnblock_migratetype(base);
    let mt = if mt >= buddy::MIGRATE_PCPTYPES {
        buddy::MIGRATE_MOVABLE
    } else {
        mt
    };
    let target = mt as usize;
    let nlists = model.pcp.lens.len();
    let bad = (target + 1) % nlists;
    let bad_order = bad / buddy::MIGRATE_PCPTYPES as usize;
    let bad_pfn = 0x1_0000_0000;
    model.pcp.lens[bad] = 1;
    model.pcp.lists[bad][0] = bad_pfn;
    model.pcp.count = 1usize << bad_order;

    parts.free_pool_mut(&mut model).unwrap();
    assert_eq!(parts.base_pfn, 0);
    assert_eq!(model.pcp.lens[bad], 1);
    assert_eq!(model.pcp.lists[bad][0], bad_pfn);
    assert!(!slabmem::is_slab(&model, base));
}

#[test]
fn pool_release_rejects_corrupt_first_buddy_before_mutation() {
    fn run(corrupt: bool, seed: u64) {
        let mut model = seeded_model();
        for pfn in [seed, seed + 1] {
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, pfn)
                .unwrap();
        }
        let mut pool = new_pool(&mut model);
        pool.alloc(&mut model).unwrap();
        let mut parts = pool.into_parts();
        let base = parts.base_pfn;
        let buddy = base ^ 1;
        let buddy_page = model.memmap.page(buddy).unwrap();
        assert!(buddy_page.is_buddy());
        assert_eq!(buddy_page.buddy_order(), 0);
        let saved_prev = buddy_page.prev;
        if corrupt {
            model.memmap.page_mut(buddy).unwrap().prev = buddy::LIST_POISON2;
        }

        let page_state = |m: &Model, pfn: u64| {
            let page = m.memmap.page(pfn).unwrap();
            (
                page.flags,
                page.next,
                page.prev,
                page.mapping,
                page.page_type(),
                page.page_private(),
                page.ref_count(),
            )
        };
        let pcp_state = |p: &buddy::PcpState| {
            (
                p.count,
                p.high,
                p.high_min,
                p.high_max,
                p.batch,
                p.flags,
                p.alloc_factor,
                p.free_count,
                p.lists,
                p.lens,
            )
        };
        let before_base = page_state(&model, base);
        let before_buddy = page_state(&model, buddy);
        let before_pcp = pcp_state(&model.pcp);
        let before_free_head = parts.free_head;
        let before_inuse = parts.inuse;
        let before_vmstat = (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b);

        if corrupt {
            assert!(matches!(
                parts.free_pool_mut(&mut model),
                Err(SlabError::Buddy(buddy::BuddyObjError::CorruptList { .. }))
            ));
            assert_eq!(parts.base_pfn, base);
            assert_eq!(parts.free_head, before_free_head);
            assert_eq!(parts.inuse, before_inuse);
            assert_eq!(
                (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b),
                before_vmstat
            );
            assert_eq!(page_state(&model, base), before_base);
            assert_eq!(page_state(&model, buddy), before_buddy);
            assert_eq!(pcp_state(&model.pcp), before_pcp);
            assert!(slabmem::is_slab(&model, base));
            model.memmap.page_mut(buddy).unwrap().prev = saved_prev;
        }

        parts.free_pool_mut(&mut model).unwrap();
        assert_eq!(parts.base_pfn, 0);
        assert_eq!(parts.inuse, 0);
        assert!(!slabmem::is_slab(&model, base));
        assert!(model.pfn_in_buddy(base).unwrap());
    }

    run(false, 508);
    run(true, 510);
}

#[test]
fn pool_release_rejects_corrupt_second_buddy_before_mutation() {
    fn run(corrupt: bool, seed: u64) {
        let mut model = seeded_model();
        for (order, pfn) in [(0, seed), (0, seed + 1), (1, seed + 2)] {
            model
                .oracle_seed_buddy_block(ZONE_DMA, order, MIGRATE_UNMOVABLE as usize, pfn)
                .unwrap();
        }
        let mut pool = new_pool(&mut model);
        pool.alloc(&mut model).unwrap();
        let mut parts = pool.into_parts();
        let base = parts.base_pfn;
        assert_eq!(base, seed);
        let first = base ^ 1;
        let second = base ^ 2;
        assert_eq!(model.memmap.page(first).unwrap().buddy_order(), 0);
        assert_eq!(model.memmap.page(second).unwrap().buddy_order(), 1);
        let saved_prev = model.memmap.page(second).unwrap().prev;
        if corrupt {
            model.memmap.page_mut(second).unwrap().prev = buddy::LIST_POISON2;
        }

        let page_state = |m: &Model, pfn: u64| {
            let page = m.memmap.page(pfn).unwrap();
            (
                page.flags,
                page.next,
                page.prev,
                page.mapping,
                page.page_type(),
                page.page_private(),
                page.ref_count(),
            )
        };
        let pcp_state = |p: &buddy::PcpState| {
            (
                p.count,
                p.high,
                p.high_min,
                p.high_max,
                p.batch,
                p.flags,
                p.alloc_factor,
                p.free_count,
                p.lists,
                p.lens,
            )
        };
        let before_base = page_state(&model, base);
        let before_first = page_state(&model, first);
        let before_second = page_state(&model, second);
        let before_pcp = pcp_state(&model.pcp);
        let before_free_head = parts.free_head;
        let before_inuse = parts.inuse;
        let before_vmstat = (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b);

        if corrupt {
            assert!(matches!(
                parts.free_pool_mut(&mut model),
                Err(SlabError::Buddy(buddy::BuddyObjError::CorruptList { .. }))
            ));
            assert_eq!(parts.base_pfn, base);
            assert_eq!(parts.free_head, before_free_head);
            assert_eq!(parts.inuse, before_inuse);
            assert_eq!(
                (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b),
                before_vmstat
            );
            assert_eq!(page_state(&model, base), before_base);
            assert_eq!(page_state(&model, first), before_first);
            assert_eq!(page_state(&model, second), before_second);
            assert_eq!(pcp_state(&model.pcp), before_pcp);
            assert!(slabmem::is_slab(&model, base));
            model.memmap.page_mut(second).unwrap().prev = saved_prev;
        }

        parts.free_pool_mut(&mut model).unwrap();
        assert_eq!(parts.base_pfn, 0);
        assert_eq!(parts.inuse, 0);
        assert!(!slabmem::is_slab(&model, base));
        assert!(model.pfn_in_buddy(base).unwrap());
    }

    run(false, 508);
    run(true, 512);
}

#[test]
fn pool_release_rejects_corrupt_final_free_list_before_mutation() {
    fn run(corrupt: bool, seed: u64) {
        let mut model = seeded_model();
        model
            .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, seed)
            .unwrap();
        let mut pool = new_pool(&mut model);
        pool.alloc(&mut model).unwrap();
        let mut parts = pool.into_parts();
        let base = parts.base_pfn;
        assert_eq!(base, seed);
        let mt = model.get_pfnblock_migratetype(base);
        let mt = if mt >= buddy::MIGRATE_PCPTYPES {
            buddy::MIGRATE_MOVABLE
        } else {
            mt
        };
        let head = &mut model.zones[ZONE_DMA].free_area[0].free_list[mt as usize];
        let saved_next = head.next;
        if corrupt {
            head.next = buddy::LIST_POISON1;
        }
        let before_head = (head.next, head.prev);
        let before_area_free = model.zones[ZONE_DMA].free_area[0].nr_free;
        let before_zone_free = model.zones[ZONE_DMA].nr_free_pages;

        let page_state = |m: &Model| {
            let page = m.memmap.page(base).unwrap();
            (
                page.flags,
                page.next,
                page.prev,
                page.mapping,
                page.page_type(),
                page.page_private(),
                page.ref_count(),
            )
        };
        let pcp_state = |p: &buddy::PcpState| {
            (
                p.count,
                p.high,
                p.high_min,
                p.high_max,
                p.batch,
                p.flags,
                p.alloc_factor,
                p.free_count,
                p.lists,
                p.lens,
            )
        };
        let before_page = page_state(&model);
        let before_pcp = pcp_state(&model.pcp);
        let before_free_head = parts.free_head;
        let before_inuse = parts.inuse;
        let before_vmstat = (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b);

        if corrupt {
            assert!(matches!(
                parts.free_pool_mut(&mut model),
                Err(SlabError::Buddy(buddy::BuddyObjError::CorruptList { .. }))
            ));
            assert_eq!(parts.base_pfn, base);
            assert_eq!(parts.free_head, before_free_head);
            assert_eq!(parts.inuse, before_inuse);
            assert_eq!(
                (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b),
                before_vmstat
            );
            assert_eq!(page_state(&model), before_page);
            assert_eq!(pcp_state(&model.pcp), before_pcp);
            let head = &model.zones[ZONE_DMA].free_area[0].free_list[mt as usize];
            assert_eq!((head.next, head.prev), before_head);
            assert_eq!(model.zones[ZONE_DMA].free_area[0].nr_free, before_area_free);
            assert_eq!(model.zones[ZONE_DMA].nr_free_pages, before_zone_free);
            assert!(slabmem::is_slab(&model, base));
            model.zones[ZONE_DMA].free_area[0].free_list[mt as usize].next = saved_next;
        }

        parts.free_pool_mut(&mut model).unwrap();
        assert_eq!(parts.base_pfn, 0);
        assert_eq!(parts.inuse, 0);
        assert!(!slabmem::is_slab(&model, base));
        assert!(model.pfn_in_buddy(base).unwrap());
    }

    run(false, 516);
    run(true, 518);
}

#[test]
fn pool_release_rejects_map_change_final_list_before_mutation() {
    let mut model = seeded_model();
    // The order-9 buddies are adjacent pageblocks with different, but
    // mergeable, migratypes. The pool allocation takes the UNMOVABLE one.
    model
        .oracle_seed_buddy_block(ZONE_DMA, 9, buddy::MIGRATE_MOVABLE as usize, 0)
        .unwrap();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 9, MIGRATE_UNMOVABLE as usize, 512)
        .unwrap();
    let mut cache = pool_cache();
    cache.object_size = 4096;
    cache.size = 4096;
    cache.oo = KmemCacheOrderObjects::oo_make(9, 4096);
    cache.min = cache.oo;
    let mut pool = BackedObjectPool::new(
        &mut model,
        &[ZONE_DMA],
        0,
        &cache,
        0,
        gfp::GFP_ALLOWED_MASK_BOOT,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .expect("order-9 pool");
    assert_eq!(pool.base_pfn, 512);
    pool.alloc(&mut model).unwrap();
    let mut parts = pool.into_parts();
    let base = parts.base_pfn;
    let before_free_head = parts.free_head;
    let before_vmstat = (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b);
    let before_buddy_order = model.memmap.page(0).unwrap().buddy_order();
    let before_buddy_mt = model.pageblock_mt_at(0);
    let before_buddy_list = list_pfns(&model, 9, buddy::MIGRATE_MOVABLE as usize);
    let before_zone = (
        model.zones[ZONE_DMA].nr_free_pages,
        model.zones[ZONE_DMA].nr_free_pages_blocks,
        model.zones[ZONE_DMA].free_area[9].nr_free,
        model.zones[ZONE_DMA].free_area[10].nr_free,
    );

    // A cross-migratetype order-9 merge reaches order 10. The current
    // preflight stops after validating that merge, so this final head is
    // not inspected before the SLUB record and vmstat are changed.
    let head = &mut model.zones[ZONE_DMA].free_area[buddy::free::MAX_PAGE_ORDER as usize].free_list
        [MIGRATE_UNMOVABLE as usize];
    let saved_next = head.next;
    head.next = buddy::LIST_POISON1;

    assert!(matches!(
        parts.free_pool_mut(&mut model),
        Err(SlabError::Buddy(buddy::BuddyObjError::CorruptList { .. }))
    ));
    assert_eq!(parts.base_pfn, base);
    assert_eq!(parts.free_head, before_free_head);
    assert_eq!(parts.inuse, 1);
    assert_eq!(
        (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b),
        before_vmstat
    );
    assert!(slabmem::is_slab(&model, base));
    assert_eq!(
        model.memmap.page(0).unwrap().buddy_order(),
        before_buddy_order
    );
    assert_eq!(model.pageblock_mt_at(0), before_buddy_mt);
    assert_eq!(
        list_pfns(&model, 9, buddy::MIGRATE_MOVABLE as usize),
        before_buddy_list
    );
    assert_eq!(
        (
            model.zones[ZONE_DMA].nr_free_pages,
            model.zones[ZONE_DMA].nr_free_pages_blocks,
            model.zones[ZONE_DMA].free_area[9].nr_free,
            model.zones[ZONE_DMA].free_area[10].nr_free,
        ),
        before_zone
    );
    assert_eq!(
        model.zones[ZONE_DMA].free_area[buddy::free::MAX_PAGE_ORDER as usize].free_list
            [MIGRATE_UNMOVABLE as usize]
            .next,
        buddy::LIST_POISON1
    );

    // Repair only the final link and retry the same owned slab.
    model.zones[ZONE_DMA].free_area[buddy::free::MAX_PAGE_ORDER as usize].free_list
        [MIGRATE_UNMOVABLE as usize]
        .next = saved_next;
    parts.free_pool_mut(&mut model).unwrap();
    assert_eq!(parts.base_pfn, 0);
    assert_eq!(parts.free_head, -1);
    assert_eq!(parts.inuse, 0);
    assert!(!slabmem::is_slab(&model, base));
    assert!(model.pfn_in_buddy(0).unwrap());
    assert_eq!(model.memmap.page(0).unwrap().buddy_order(), 10);
    assert_eq!(model.pageblock_mt_at(0), MIGRATE_UNMOVABLE);
    assert!(!list_pfns(&model, 9, buddy::MIGRATE_MOVABLE as usize).contains(&0));
}

#[test]
fn pool_release_map_change_higher_buddy_control() {
    let mut model = seeded_model();
    // The target stays at PFN 0 while the higher buddy's pageblock changes.
    model
        .oracle_seed_buddy_block(ZONE_DMA, 9, MIGRATE_UNMOVABLE as usize, 0)
        .unwrap();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 9, buddy::MIGRATE_MOVABLE as usize, 512)
        .unwrap();
    let mut cache = pool_cache();
    cache.object_size = 4096;
    cache.size = 4096;
    cache.oo = KmemCacheOrderObjects::oo_make(9, 4096);
    cache.min = cache.oo;
    let mut pool = BackedObjectPool::new(
        &mut model,
        &[ZONE_DMA],
        0,
        &cache,
        0,
        gfp::GFP_ALLOWED_MASK_BOOT,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .expect("order-9 pool");
    assert_eq!(pool.base_pfn, 0);
    pool.alloc(&mut model).unwrap();
    let mut parts = pool.into_parts();

    parts.free_pool_mut(&mut model).unwrap();
    assert_eq!(parts.free_head, -1);
    assert_eq!(parts.inuse, 0);
    assert!(!slabmem::is_slab(&model, 0));
    assert!(model.pfn_in_buddy(0).unwrap());
    assert_eq!(model.memmap.page(0).unwrap().buddy_order(), 10);
    assert_eq!(model.pageblock_mt_at(0), MIGRATE_UNMOVABLE);
    assert_eq!(model.pageblock_mt_at(512), MIGRATE_UNMOVABLE);
    assert!(!list_pfns(&model, 9, buddy::MIGRATE_MOVABLE as usize).contains(&512));
}

#[test]
fn pool_release_rejects_cross_list_links_before_mutation() {
    let mut model = seeded_model();
    for (order, pfn) in [(0, 0), (0, 1), (1, 2)] {
        model
            .oracle_seed_buddy_block(ZONE_DMA, order, MIGRATE_UNMOVABLE as usize, pfn)
            .unwrap();
    }
    let mut pool = new_pool(&mut model);
    assert_eq!(pool.base_pfn, 0);
    pool.alloc(&mut model).unwrap();
    let mut parts = pool.into_parts();
    let base = parts.base_pfn;
    let before_free_head = parts.free_head;
    let before_vmstat = (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b);
    let before_zone = (
        model.zones[ZONE_DMA].nr_free_pages,
        model.zones[ZONE_DMA].free_area[0].nr_free,
        model.zones[ZONE_DMA].free_area[1].nr_free,
        model.zones[ZONE_DMA].free_area[2].nr_free,
    );
    let saved_next = model.memmap.page(1).unwrap().next;
    let saved_prev = model.memmap.page(2).unwrap().prev;

    // Each link resolves to an arena page in isolation. The first real
    // deletion changes page 2's prev link to the order-0 list head, making
    // the second deletion fail only after the SLUB and buddy mutations.
    model.memmap.page_mut(1).unwrap().next = model.memmap.list_key_of(2);
    model.memmap.page_mut(2).unwrap().prev = model.memmap.list_key_of(1);

    assert!(parts.free_pool_mut(&mut model).is_err());
    assert_eq!(parts.base_pfn, base);
    assert_eq!(parts.free_head, before_free_head);
    assert_eq!(
        (parts.vmstat.reclaimable_b, parts.vmstat.unreclaimable_b),
        before_vmstat
    );
    assert!(slabmem::is_slab(&model, base));
    assert!(model.memmap.page(1).unwrap().is_buddy());
    assert_eq!(model.memmap.page(1).unwrap().buddy_order(), 0);
    assert!(model.memmap.page(2).unwrap().is_buddy());
    assert_eq!(model.memmap.page(2).unwrap().buddy_order(), 1);
    assert_eq!(
        (
            model.zones[ZONE_DMA].nr_free_pages,
            model.zones[ZONE_DMA].free_area[0].nr_free,
            model.zones[ZONE_DMA].free_area[1].nr_free,
            model.zones[ZONE_DMA].free_area[2].nr_free,
        ),
        before_zone
    );

    // Restore only the two cross-list links and retry the same slab.
    model.memmap.page_mut(1).unwrap().next = saved_next;
    model.memmap.page_mut(2).unwrap().prev = saved_prev;
    parts.free_pool_mut(&mut model).unwrap();
    assert_eq!(parts.base_pfn, 0);
    assert_eq!(parts.free_head, -1);
    assert_eq!(parts.inuse, 0);
    assert!(!slabmem::is_slab(&model, base));
    assert!(model.pfn_in_buddy(0).unwrap());
    assert_eq!(model.memmap.page(0).unwrap().buddy_order(), 2);
}

#[test]
fn alloc_write_failure_restores_freelist() {
    let mut model = seeded_model();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 504)
        .unwrap();
    let mut pool = new_pool(&mut model);
    let head = pool.free_head;
    let inuse = pool.inuse;
    let expected = object_address(pool.base_pfn, pool.cache.size, head as u32);

    // The freepointer at offset 32 is readable, but a 64-byte record is
    // not. The failed write must not consume the freelist head.
    let original_window = core::mem::replace(
        &mut model.page_data,
        buddy::PageData::new(pool.base_pfn, Box::leak(vec![0u8; 40].into_boxed_slice())),
    );
    let result = pool.alloc_write(&mut model, &[0xAB; 64]);
    model.page_data = original_window;
    assert!(matches!(
        result,
        Err(SlabError::BackingOutOfRange(addr, 64)) if addr == expected
    ));
    assert_eq!(pool.free_head, head);
    assert_eq!(pool.inuse, inuse);

    let oversize = pool.alloc_write(&mut model, &[0xAB; 65]);
    assert!(matches!(
        oversize,
        Err(SlabError::BackingOutOfRange(addr, 65)) if addr == expected
    ));
    assert_eq!(pool.free_head, head);
    assert_eq!(pool.inuse, inuse);

    let addr = pool.alloc_write(&mut model, &[0xAB; 64]).unwrap();
    assert_eq!(addr, expected);
    let mut got = [0u8; 64];
    pool.read_object(&model, addr, &mut got).unwrap();
    assert!(got.iter().all(|&b| b == 0xAB));
}

#[test]
fn pool_record_inuse_tracks_alloc_and_free() {
    let mut model = seeded_model();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 510)
        .unwrap();
    let mut pool = new_pool(&mut model);
    let base = pool.base_pfn;
    assert_eq!(slabmem::inuse(&model, base).unwrap(), 0);

    let a = pool.alloc(&mut model).unwrap();
    assert_eq!(slabmem::freelist_head(&model, base).unwrap(), 1);
    let _b = pool.alloc(&mut model).unwrap();
    assert_eq!(pool.inuse, 2);
    assert_eq!(slabmem::inuse(&model, base).unwrap(), 2);
    assert_eq!(slabmem::freelist_head(&model, base).unwrap(), 2);

    pool.free(&mut model, a).unwrap();
    assert_eq!(pool.inuse, 1);
    assert_eq!(slabmem::inuse(&model, base).unwrap(), 1);
    assert_eq!(slabmem::freelist_head(&model, base).unwrap(), 0);

    let before = slabmem::inuse(&model, base).unwrap();
    let before_head = slabmem::freelist_head(&model, base).unwrap();
    assert!(pool.alloc_write(&mut model, &[0xAB; 65]).is_err());
    assert_eq!(pool.inuse, before);
    assert_eq!(slabmem::inuse(&model, base).unwrap(), before);
    assert_eq!(slabmem::freelist_head(&model, base).unwrap(), before_head);

    let local = pool.inuse;
    slabmem::set_inuse(&mut model, base, local + 1).unwrap();
    assert!(matches!(
        pool.alloc(&mut model),
        Err(SlabError::PoolInuseMismatch(recorded, expected))
            if recorded == local + 1 && expected == local
    ));
    assert_eq!(pool.inuse, local);
    assert_eq!(slabmem::inuse(&model, base).unwrap(), local + 1);
    slabmem::set_inuse(&mut model, base, local).unwrap();
}

#[test]
fn pool_constructs_once_and_rejects_stale_head_before_mutation() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let mut model = seeded_model();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 511)
        .unwrap();
    let mut cache = pool_cache();
    cache.object_size = 32;
    cache.ctor = Some(|bytes| {
        CALLS.fetch_add(1, Ordering::Relaxed);
        bytes[..32].fill(0xa5);
    });
    let mut pool = BackedObjectPool::new(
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
    let base = pool.base_pfn;
    assert_eq!(CALLS.load(Ordering::Relaxed), 16);
    let object = pool.alloc(&mut model).unwrap();
    let mut data = [0; 32];
    pool.read_object(&model, object, &mut data).unwrap();
    assert_eq!(data, [0xa5; 32]);
    pool.write_object(&mut model, object, &[0x75; 32]).unwrap();
    slabmem::set_freelist_head(&mut model, base, 2).unwrap();
    assert!(matches!(
        pool.alloc(&mut model),
        Err(SlabError::PoolRecordConflict(1, _, 2, _))
    ));
    assert!(matches!(
        pool.free(&mut model, object),
        Err(SlabError::PoolRecordConflict(1, _, 2, _))
    ));
    assert_eq!((pool.free_head, pool.inuse), (1, 1));
    assert_eq!(slabmem::freelist_head(&model, base).unwrap(), 2);
    assert_eq!(slabmem::inuse(&model, base).unwrap(), 1);
    slabmem::set_freelist_head(&mut model, base, 1).unwrap();
    pool.free(&mut model, object).unwrap();
    assert_eq!(pool.alloc(&mut model).unwrap(), object);
    pool.read_object(&model, object, &mut data).unwrap();
    assert_eq!(data, [0x75; 32]);
    assert_eq!(CALLS.load(Ordering::Relaxed), 16);
}
