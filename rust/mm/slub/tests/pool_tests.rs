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
