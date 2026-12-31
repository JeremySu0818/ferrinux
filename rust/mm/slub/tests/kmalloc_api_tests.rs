// SPDX-License-Identifier: GPL-2.0-only
//! Public `kmalloc` family pins (include/linux/slab.h,
//! mm/slub.c:5475, 6963): the `ZERO_SIZE_PTR` gate,
//! `__GFP_ZERO` zeroing, `kmalloc_array` overflow, and the
//! `krealloc` preserve / copy / free decisions.

use buddy::{
    zone_spans, BuddyObjModel, MemmapSpan, PageArena, SectionTable, MIGRATE_UNMOVABLE,
    NR_SECTION_ROOTS, PAGES_PER_SECTION, SECTION_MAP_SIZE, ZONE_DMA,
};
use memblock::RegionList;
use slub::cache::KmemCache;
use slub::geometry::{KmemCacheOrderObjects, OO_SHIFT};
use slub::gfp;
use slub::kmalloc::KmallocCacheType;
use slub::kmalloc_api::{
    kcalloc, kmalloc, kmalloc_array, krealloc, kzalloc, pending_krealloc, take_pending_krealloc,
};
use slub::ksize::ZERO_SIZE_PTR;
use slub::sheaf::{new_slab, KreallocPendingStage, SlubState, GFP_KERNEL, SHEAF_NONE};
use slub::slab::{alloc_from_new_slab, SlabError, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};
use slub::slabmem;

/// The live-slab count (the memmap enumeration — the `Q` summary's
/// slab count, the old `SlabTable::len` replacement).
fn slab_count(model: &buddy::BuddyObjModel<'_>) -> usize {
    let mut n = 0usize;
    let mut cb = |_| n += 1;
    slub::slabmem::for_each_slab(model, &mut cb);
    n
}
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
    // SAFETY (test): leaked buffer, sized `need + 2 MiB`; the roots
    // slice and the bump cursor regions are disjoint; base is
    // 2 MiB-aligned.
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
    memory.add(0, 16 << 20).unwrap();
    let spans = zone_spans(&memory, 0x1000);
    let arena = PageArena::new(sparse_backing(&memory));
    let mut m = BuddyObjModel::new(ZONE_BASE, arena, page_window(), &spans, false);
    m.memmap_init(&memory, 0x1000).unwrap();
    m.memmap_init_reserved_pages(&RegionList::new(), 0x1000)
        .unwrap();
    m
}

fn oo(order: u32, objects: u32) -> KmemCacheOrderObjects {
    KmemCacheOrderObjects {
        x: (order << OO_SHIFT) + objects,
    }
}

fn bucket_cache(name: &'static str, size: u32, order: u32, objects: u32) -> KmemCache {
    let mut c = KmemCache::new_zero();
    c.name = name;
    c.object_size = size;
    c.size = size;
    c.allocflags = gfp::GFP_COMP;
    c.oo = oo(order, objects);
    c.min = oo(order, objects);
    c.sheaf_capacity = 4;
    c
}

/// Two buckets: idx 6 (64-byte requests, 128-byte objects)
/// and idx 13 (8192-byte requests), each with a main sheaf
/// and an allocated barn.
fn setup(state: &mut SlubState, model: &mut Model) {
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 2000)
        .unwrap();
    model
        .oracle_seed_buddy_block(ZONE_DMA, 1, MIGRATE_UNMOVABLE as usize, 2010)
        .unwrap();
    // An order-4 block for the large-kmalloc tests (9000 bytes).
    model
        .oracle_seed_buddy_block(ZONE_DMA, 4, MIGRATE_UNMOVABLE as usize, 2048)
        .unwrap();
    let small = state
        .registry
        .insert(bucket_cache("kmalloc-128", 128, 0, 32))
        .unwrap();
    let big = state
        .registry
        .insert(bucket_cache("kmalloc-8192", 8192, 1, 1))
        .unwrap();
    for (id, idx) in [(small, 6), (big, 13)] {
        state.barns[id as usize].allocated = true;
        state.kmalloc_maps.caches[KmallocCacheType::Normal as usize][idx] = id;
    }
    // Pre-fill each main sheaf from a real slab so the fast
    // path serves the allocations (no empty-main replace).
    for (id, base_pfn, count) in [(small, 2000u64, 4u32), (big, 2010, 1)] {
        let zonelist = [ZONE_DMA];
        let slab = new_slab(
            state,
            model,
            &zonelist,
            id,
            0,
            SLAB_ALLOC_DEFAULT,
            NUMA_NO_NODE,
        )
        .unwrap()
        .expect("seeded slab");
        assert_eq!(slab.base_pfn, base_pfn);
        let mut out = vec![0u64; count as usize];
        let s = *state.registry.get(id).unwrap();
        alloc_from_new_slab(
            &mut *model,
            &mut state.node_lists[id as usize],
            &s,
            base_pfn,
            &mut out,
            count,
        )
        .unwrap();
        let main = state.sheaf_pool.alloc(id, 4).unwrap();
        let sheaf = state.sheaf_pool.get_mut(main).unwrap();
        sheaf.objects[..count as usize].copy_from_slice(&out);
        sheaf.size = count;
        state.cache_sheaves[id as usize].percpu[0].main = main;
    }
}

#[test]
fn kmalloc_zero_returns_sentinel() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let before = slab_count(&model);
    assert_eq!(
        kmalloc(&mut state, &mut model, &zonelist, 0, GFP_KERNEL).unwrap(),
        Some(ZERO_SIZE_PTR)
    );
    assert_eq!(slab_count(&model), before, "no slab allocated for size 0");
}

#[test]
fn kmalloc_and_kzalloc_zeroing() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("alloc");
    // Stamp the object, free it back to the main sheaf.
    slabmem::write_bytes(&mut model, p, &[0xFF; 64]).unwrap();
    let cache_id = slabmem::cache_id(&model, p >> 12).unwrap();
    slub::large::kfree(&mut state, &mut model, &zonelist, cache_id, p).unwrap();
    // kzalloc re-takes the same object from the sheaf and zeroes it.
    let q = kzalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("kzalloc");
    assert_eq!(q, p);
    let mut buf = [0xFFu8; 64];
    slabmem::read_into(&model, q, &mut buf).unwrap();
    assert!(buf.iter().all(|&b| b == 0), "kzalloc must zero the object");
}

#[test]
fn kzalloc_zeroes_full_cache_object() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("alloc");
    slabmem::write_bytes(&mut model, p, &[0xA5; 128]).unwrap();
    let cache_id = slabmem::cache_id(&model, p >> 12).unwrap();
    slub::large::kfree(&mut state, &mut model, &zonelist, cache_id, p).unwrap();

    let q = kzalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("kzalloc");
    assert_eq!(q, p, "the recycled object must be the one under test");
    let mut buf = [0xA5u8; 128];
    slabmem::read_into(&model, q, &mut buf).unwrap();
    assert!(
        buf.iter().all(|&b| b == 0),
        "the whole cache object, not only the requested 64 bytes, must be zero"
    );
}

#[test]
fn kzalloc_slab_zeroing_failure_releases_replacement() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("alloc");
    slabmem::write_bytes(&mut model, p, &[0xA5; 128]).unwrap();
    let cache_id = slabmem::cache_id(&model, p >> 12).unwrap();
    slub::large::kfree(&mut state, &mut model, &zonelist, cache_id, p).unwrap();
    let inuse_before = slabmem::inuse(&model, p >> 12).unwrap();
    let mut before = [0u8; 128];
    slabmem::read_into(&model, p, &mut before).unwrap();

    // Keep the freepointer byte range available for cleanup, but make the
    // full 128-byte zeroing preflight fail before any object byte changes.
    let short_len = p as usize + 64;
    let original_window = core::mem::replace(
        &mut model.page_data,
        buddy::PageData::new(0, Box::leak(vec![0u8; short_len].into_boxed_slice())),
    );
    let result = kzalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL);
    model.page_data = original_window;
    assert_eq!(result, Err(SlabError::BackingOutOfRange(p, 128)));
    assert_eq!(slabmem::inuse(&model, p >> 12).unwrap(), inuse_before);
    let mut after = [0u8; 128];
    slabmem::read_into(&model, p, &mut after).unwrap();
    assert_eq!(after, before, "cleanup must not leave a partial zeroing");

    let q = kzalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("retry after repair");
    assert_eq!(q, p);
    let mut buf = [0xA5u8; 128];
    slabmem::read_into(&model, q, &mut buf).unwrap();
    assert!(buf.iter().all(|&b| b == 0));
}

#[test]
fn kzalloc_zeroes_large_allocation_span() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 9000, GFP_KERNEL)
        .unwrap()
        .expect("large alloc");
    let order = state.large_kmalloc.order_at(p >> 12).unwrap();
    let span = (slub::geometry::PAGE_SIZE as usize) << order;
    model.page_data.write_bytes(p, &vec![0xA5; span]).unwrap();
    slub::large::kfree(&mut state, &mut model, &zonelist, 0, p).unwrap();

    let q = kzalloc(&mut state, &mut model, &zonelist, 9000, GFP_KERNEL)
        .unwrap()
        .expect("large kzalloc");
    assert_eq!(q, p, "the recycled large range must be the one under test");
    let mut buf = vec![0xA5u8; span];
    model.page_data.read_bytes(q, &mut buf).unwrap();
    assert!(
        buf.iter().all(|&b| b == 0),
        "the whole large allocation span must be zero"
    );
}

#[test]
fn kzalloc_large_zeroing_failure_releases_replacement() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 9000, GFP_KERNEL)
        .unwrap()
        .expect("large alloc");
    let order = state.large_kmalloc.order_at(p >> 12).unwrap();
    let span = (slub::geometry::PAGE_SIZE as usize) << order;
    model.page_data.write_bytes(p, &vec![0xA5; span]).unwrap();
    slub::large::kfree(&mut state, &mut model, &zonelist, 0, p).unwrap();
    let vmstat_before = state.vmstat.unreclaimable_b;

    let original_window = core::mem::replace(
        &mut model.page_data,
        buddy::PageData::new(0, Box::leak(vec![0u8; 0].into_boxed_slice())),
    );
    let result = kzalloc(&mut state, &mut model, &zonelist, 9000, GFP_KERNEL);
    model.page_data = original_window;
    assert_eq!(result, Err(SlabError::BackingOutOfRange(p, span)));
    assert!(state.large_kmalloc.is_empty(), "replacement was released");
    assert_eq!(state.vmstat.unreclaimable_b, vmstat_before);
    let mut before_retry = vec![0u8; span];
    model.page_data.read_bytes(p, &mut before_retry).unwrap();
    assert!(before_retry.iter().all(|&b| b == 0xA5));

    let q = kzalloc(&mut state, &mut model, &zonelist, 9000, GFP_KERNEL)
        .unwrap()
        .expect("retry after repair");
    assert_eq!(q, p);
    let mut buf = vec![0xA5u8; span];
    model.page_data.read_bytes(q, &mut buf).unwrap();
    assert!(buf.iter().all(|&b| b == 0));
}

#[test]
fn kmalloc_array_overflow_is_null() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    assert_eq!(
        kmalloc_array(&mut state, &mut model, &zonelist, u32::MAX, 2, GFP_KERNEL).unwrap(),
        None
    );
    assert!(
        kmalloc_array(&mut state, &mut model, &zonelist, 4, 16, GFP_KERNEL)
            .unwrap()
            .is_some()
    );
    assert!(
        kcalloc(&mut state, &mut model, &zonelist, 2, 32, GFP_KERNEL)
            .unwrap()
            .is_some()
    );
}

#[test]
fn krealloc_preserve_grow_and_zero_size() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("alloc");
    slabmem::write_bytes(&mut model, p, &[0xAB; 64]).unwrap();
    // Shrink within the bucket (object_size 128): preserved.
    assert_eq!(
        krealloc(&mut state, &mut model, &zonelist, p, 32, GFP_KERNEL).unwrap(),
        Some(p)
    );
    // Grow past the bucket: allocate, copy 64 bytes, free old.
    let q = krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL)
        .unwrap()
        .expect("grow");
    assert_ne!(q, p);
    let mut buf = [0u8; 64];
    slabmem::read_into(&model, q, &mut buf).unwrap();
    assert!(buf.iter().all(|&b| b == 0xAB), "the first 64 bytes move");
    // Zero size: free and return the sentinel.
    assert_eq!(
        krealloc(&mut state, &mut model, &zonelist, q, 0, GFP_KERNEL).unwrap(),
        Some(ZERO_SIZE_PTR)
    );
}

#[test]
fn krealloc_zeroes_spare_slab_bytes_when_preserved() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("alloc");
    slabmem::write_bytes(&mut model, p, &[0xA5; 128]).unwrap();

    // The preserved-path tail clear is also atomic on a short window.
    let short_len = p as usize + 96;
    let original_window = core::mem::replace(
        &mut model.page_data,
        buddy::PageData::new(0, Box::leak(vec![0u8; short_len].into_boxed_slice())),
    );
    let failed = krealloc(
        &mut state,
        &mut model,
        &zonelist,
        p,
        32,
        GFP_KERNEL | gfp::GFP_ZERO,
    );
    model.page_data = original_window;
    assert_eq!(failed, Err(SlabError::BackingOutOfRange(p + 32, 96)));
    let mut unchanged = [0u8; 128];
    slabmem::read_into(&model, p, &mut unchanged).unwrap();
    assert!(unchanged.iter().all(|&b| b == 0xA5));

    let q = krealloc(
        &mut state,
        &mut model,
        &zonelist,
        p,
        32,
        GFP_KERNEL | gfp::GFP_ZERO,
    )
    .unwrap()
    .expect("preserved allocation");
    assert_eq!(q, p);
    let mut buf = [0xA5u8; 128];
    slabmem::read_into(&model, q, &mut buf).unwrap();
    assert!(buf[..32].iter().all(|&b| b == 0xA5));
    assert!(buf[32..].iter().all(|&b| b == 0));
}

#[test]
fn krealloc_zeroes_spare_large_bytes_when_preserved() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 9000, GFP_KERNEL)
        .unwrap()
        .expect("large alloc");
    let order = state.large_kmalloc.order_at(p >> 12).unwrap();
    let span = (slub::geometry::PAGE_SIZE as usize) << order;
    model.page_data.write_bytes(p, &vec![0xA5; span]).unwrap();
    let new_size = 8192usize;

    let q = krealloc(
        &mut state,
        &mut model,
        &zonelist,
        p,
        new_size as u32,
        GFP_KERNEL | gfp::GFP_ZERO,
    )
    .unwrap()
    .expect("preserved large allocation");
    assert_eq!(q, p);
    let mut buf = vec![0xA5u8; span];
    model.page_data.read_bytes(q, &mut buf).unwrap();
    assert!(buf[..new_size].iter().all(|&b| b == 0xA5));
    assert!(buf[new_size..].iter().all(|&b| b == 0));
}

#[test]
fn krealloc_null_and_unknown() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    assert!(
        krealloc(&mut state, &mut model, &zonelist, 0, 64, GFP_KERNEL)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        krealloc(
            &mut state,
            &mut model,
            &zonelist,
            0xdead_beef,
            64,
            GFP_KERNEL
        ),
        Err(SlabError::KreallocUnknownObject(0xdead_beef))
    );
}

#[test]
fn krealloc_large_grow_copies_and_frees_old() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    // Supply an order-5 block for the 70,000-byte replacement. The old
    // 9,000-byte allocation is served from the order-4 fixture block.
    model
        .oracle_seed_buddy_block(ZONE_DMA, 5, MIGRATE_UNMOVABLE as usize, 2112)
        .unwrap();
    let zonelist = [ZONE_DMA];
    let addr = kmalloc(&mut state, &mut model, &zonelist, 9000, GFP_KERNEL)
        .unwrap()
        .expect("large alloc");
    let old_order = state.large_kmalloc.order_at(addr >> 12).unwrap();
    let old_span = (slub::geometry::PAGE_SIZE as usize) << old_order;
    let pattern = (0..old_span).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    model.page_data.write_bytes(addr, &pattern).unwrap();
    let charge_before = state.vmstat.unreclaimable_b;

    let new = krealloc(&mut state, &mut model, &zonelist, addr, 70000, GFP_KERNEL)
        .unwrap()
        .expect("large growth");
    assert_ne!(new, addr, "the replacement is allocated before old free");
    assert!(!state.large_kmalloc.contains(addr >> 12));
    assert!(state.large_kmalloc.contains(new >> 12));
    let new_order = state.large_kmalloc.order_at(new >> 12).unwrap();
    let new_span = (slub::geometry::PAGE_SIZE as usize) << new_order;
    assert_eq!(
        state.vmstat.unreclaimable_b,
        charge_before - old_span as u64 + new_span as u64
    );
    let mut copied = vec![0u8; old_span];
    model.page_data.read_bytes(new, &mut copied).unwrap();
    assert_eq!(copied, pattern, "the complete old page span moves");
}

#[test]
fn krealloc_slab_to_large_copies_and_frees_old() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let old = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("old slab alloc");
    let pattern = [0xA5u8; 128];
    slabmem::write_bytes(&mut model, old, &pattern).unwrap();
    let small_id = state.kmalloc_maps.caches[KmallocCacheType::Normal as usize][6];
    let small_main = state.cache_sheaves[small_id as usize].percpu[0].main;
    let old_sheaf_size = state.sheaf_pool.get(small_main).unwrap().size;

    let new = krealloc(&mut state, &mut model, &zonelist, old, 9000, GFP_KERNEL)
        .unwrap()
        .expect("large replacement");
    assert_ne!(new, old);
    assert!(state.large_kmalloc.contains(new >> 12));
    // The pinned free_to_pcs fast path publishes the old object to the
    // sheaf; the slab inuse counter is updated by a later slab flush.
    let sheaf = state.sheaf_pool.get(small_main).unwrap();
    assert_eq!(sheaf.size, old_sheaf_size + 1);
    assert_eq!(sheaf.objects[old_sheaf_size as usize], old);
    let mut copied = [0u8; 128];
    model.page_data.read_bytes(new, &mut copied).unwrap();
    assert_eq!(copied, pattern);
}

#[test]
fn krealloc_large_source_copy_failure_preserves_old_and_releases_replacement() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 5, MIGRATE_UNMOVABLE as usize, 2112)
        .unwrap();
    let zonelist = [ZONE_DMA];
    let addr = kmalloc(&mut state, &mut model, &zonelist, 9000, GFP_KERNEL)
        .unwrap()
        .expect("large alloc");
    let old_order = state.large_kmalloc.order_at(addr >> 12).unwrap();
    let old_span = (slub::geometry::PAGE_SIZE as usize) << old_order;
    let pattern = (0..old_span).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    model.page_data.write_bytes(addr, &pattern).unwrap();
    let large_before = state.large_kmalloc;
    let charge_before = state.vmstat.unreclaimable_b;

    // Large allocation itself needs no byte window. The source copy does,
    // so fail before the first read and require replacement cleanup.
    let original_window = core::mem::replace(
        &mut model.page_data,
        buddy::PageData::new(0, Box::leak(vec![0u8; 0].into_boxed_slice())),
    );
    let result = krealloc(&mut state, &mut model, &zonelist, addr, 70000, GFP_KERNEL);
    model.page_data = original_window;
    assert!(matches!(result, Err(SlabError::BackingOutOfRange(..))));

    let mut old = vec![0u8; old_span];
    model.page_data.read_bytes(addr, &mut old).unwrap();
    assert_eq!(old, pattern, "the old large allocation is untouched");
    assert_eq!(state.large_kmalloc.len(), large_before.len());
    for i in 0..large_before.len() {
        assert_eq!(state.large_kmalloc.range_at(i), large_before.range_at(i));
    }
    assert_eq!(state.vmstat.unreclaimable_b, charge_before);
}

#[test]
fn krealloc_copy_failure_frees_replacement_and_preserves_old() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("old allocation");
    slabmem::write_bytes(&mut model, p, &[0xAB; 64]).unwrap();

    let big_id = state.kmalloc_maps.caches[KmallocCacheType::Normal as usize][13];
    let big_main = state.cache_sheaves[big_id as usize].percpu[0].main;
    let new = {
        let sheaf = state.sheaf_pool.get(big_main).unwrap();
        assert_eq!(sheaf.size, 1);
        sheaf.objects[0]
    };
    let small_id = state.kmalloc_maps.caches[KmallocCacheType::Normal as usize][6];
    let small_main = state.cache_sheaves[small_id as usize].percpu[0].main;
    let old_sheaf_size = state.sheaf_pool.get(small_main).unwrap().size;

    // The replacement comes from the nonempty big-cache sheaf, so its
    // allocation needs no byte window. The source copy then fails loudly.
    let original_window = core::mem::replace(
        &mut model.page_data,
        buddy::PageData::new(0, Box::leak(vec![0u8; 0].into_boxed_slice())),
    );
    let result = krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL);
    model.page_data = original_window;
    assert_eq!(result, Err(SlabError::BackingOutOfRange(p, 128)));

    let mut old = [0u8; 64];
    slabmem::read_into(&model, p, &mut old).unwrap();
    assert!(old.iter().all(|&b| b == 0xAB));
    assert_eq!(
        state.sheaf_pool.get(small_main).unwrap().size,
        old_sheaf_size
    );
    let sheaf = state.sheaf_pool.get(big_main).unwrap();
    assert_eq!(sheaf.size, 1, "replacement was not returned to its sheaf");
    assert_eq!(sheaf.objects[0], new);
}

#[test]
fn krealloc_large_copy_failure_frees_replacement_and_preserves_old() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("old allocation");
    slabmem::write_bytes(&mut model, p, &[0xAB; 64]).unwrap();
    let large_before = state.large_kmalloc;

    let original_window = core::mem::replace(
        &mut model.page_data,
        buddy::PageData::new(0, Box::leak(vec![0u8; 0].into_boxed_slice())),
    );
    let result = krealloc(&mut state, &mut model, &zonelist, p, 9000, GFP_KERNEL);
    model.page_data = original_window;
    assert_eq!(result, Err(SlabError::BackingOutOfRange(p, 128)));

    let mut old = [0u8; 64];
    slabmem::read_into(&model, p, &mut old).unwrap();
    assert!(old.iter().all(|&b| b == 0xAB));
    assert_eq!(state.large_kmalloc.len(), large_before.len());
    for i in 0..large_before.len() {
        assert_eq!(state.large_kmalloc.range_at(i), large_before.range_at(i));
    }
}

#[test]
fn krealloc_replacement_allocation_failure_preserves_old() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("old allocation");
    slabmem::write_bytes(&mut model, p, &[0xAB; 64]).unwrap();
    let old_base = p >> 12;
    let old_inuse = slabmem::inuse(&model, old_base).unwrap();

    let mut allocation_failed = false;
    for _ in 0..16 {
        match kmalloc(&mut state, &mut model, &zonelist, 8192, GFP_KERNEL) {
            Ok(Some(_)) => {}
            Ok(None) | Err(_) => {
                allocation_failed = true;
                break;
            }
        }
    }
    assert!(allocation_failed, "big-cache fixture did not exhaust");

    let result = krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL);
    assert!(matches!(result, Ok(None) | Err(_)));
    let mut old = [0u8; 64];
    slabmem::read_into(&model, p, &mut old).unwrap();
    assert!(old.iter().all(|&b| b == 0xAB));
    assert_eq!(slabmem::inuse(&model, old_base).unwrap(), old_inuse);
}

#[test]
fn krealloc_old_free_underflow_preserves_state() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("old allocation");
    slabmem::write_bytes(&mut model, p, &[0xAB; 64]).unwrap();
    let old_base = p >> 12;
    slabmem::set_pfmemalloc(&mut model, old_base).unwrap();
    slabmem::set_inuse(&mut model, old_base, 0).unwrap();

    let big_id = state.kmalloc_maps.caches[KmallocCacheType::Normal as usize][13];
    let big_main = state.cache_sheaves[big_id as usize].percpu[0].main;
    let new = {
        let sheaf = state.sheaf_pool.get(big_main).unwrap();
        assert_eq!(sheaf.size, 1);
        sheaf.objects[0]
    };
    // The invalid old inuse count is rejected before a replacement is
    // allocated, so the big-cache sheaf must retain its original object.
    let result = krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL);
    assert_eq!(result, Err(SlabError::InuseUnderflow(0, 1)));

    let mut old = [0u8; 64];
    slabmem::read_into(&model, p, &mut old).unwrap();
    assert!(old.iter().all(|&b| b == 0xAB));
    assert_eq!(slabmem::inuse(&model, old_base).unwrap(), 0);
    let sheaf = state.sheaf_pool.get(big_main).unwrap();
    assert_eq!(
        sheaf.size, 1,
        "replacement was allocated despite the old-free preflight failure"
    );
    assert_eq!(sheaf.objects[0], new);
}

#[test]
fn krealloc_cleanup_failure_preserves_identities_and_retries() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("old allocation");
    slabmem::write_bytes(&mut model, p, &[0xAB; 64]).unwrap();

    let big_id = state.kmalloc_maps.caches[KmallocCacheType::Normal as usize][13];
    let big_main = state.cache_sheaves[big_id as usize].percpu[0].main;
    let new = {
        let sheaf = state.sheaf_pool.get(big_main).unwrap();
        assert_eq!(sheaf.size, 1);
        sheaf.objects[0]
    };
    let big_base = new >> 12;
    let big_inuse = slabmem::inuse(&model, big_base).unwrap();
    // The replacement can still be popped from its sheaf, but its cleanup
    // preflight now fails before entering kfree. The original copy error and
    // both identities must remain available for a later retry.
    slabmem::set_inuse(&mut model, big_base, 0).unwrap();
    let original_window = core::mem::replace(
        &mut model.page_data,
        buddy::PageData::new(0, Box::leak(vec![0u8; 0].into_boxed_slice())),
    );
    let result = krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL);
    model.page_data = original_window;
    assert_eq!(result, Err(SlabError::InuseUnderflow(0, 1)));

    let pending = pending_krealloc(&state).expect("replacement ownership record");
    assert_eq!(pending.old, p);
    assert_eq!(pending.replacement, new);
    assert_eq!(
        pending.stage,
        KreallocPendingStage::Cleanup { started: false }
    );
    assert_eq!(pending.original_error, SlabError::BackingOutOfRange(p, 128));
    assert_eq!(pending.cleanup_error, Some(SlabError::InuseUnderflow(0, 1)));
    let mut old = [0u8; 64];
    slabmem::read_into(&model, p, &mut old).unwrap();
    assert!(old.iter().all(|&b| b == 0xAB));
    assert_eq!(state.sheaf_pool.get(big_main).unwrap().size, 0);

    // Repair only the invalid model precondition. Retrying the same public
    // call finishes replacement cleanup and returns the original copy error.
    slabmem::set_inuse(&mut model, big_base, big_inuse).unwrap();
    assert_eq!(
        krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL),
        Err(SlabError::BackingOutOfRange(p, 128))
    );
    assert!(pending_krealloc(&state).is_none());
    let sheaf = state.sheaf_pool.get(big_main).unwrap();
    assert_eq!(sheaf.size, 1);
    assert_eq!(sheaf.objects[0], new);

    // A subsequent call is a fresh operation and can reuse the old object and
    // the just-recycled replacement through the real allocator path.
    let q = krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL)
        .unwrap()
        .expect("retry after cleanup repair");
    assert_eq!(q, new);
    assert!(pending_krealloc(&state).is_none());
    let mut copied = [0u8; 64];
    slabmem::read_into(&model, q, &mut copied).unwrap();
    assert!(copied.iter().all(|&b| b == 0xAB));
}

#[test]
fn krealloc_old_free_started_rejects_blind_retry() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("old allocation");
    slabmem::write_bytes(&mut model, p, &[0xAB; 64]).unwrap();

    let small_id = state.kmalloc_maps.caches[KmallocCacheType::Normal as usize][6];
    let small_main = state.cache_sheaves[small_id as usize].percpu[0].main;
    let big_id = state.kmalloc_maps.caches[KmallocCacheType::Normal as usize][13];
    let big_main = state.cache_sheaves[big_id as usize].percpu[0].main;
    let new = {
        let sheaf = state.sheaf_pool.get(big_main).unwrap();
        assert_eq!(sheaf.size, 1);
        sheaf.objects[0]
    };
    // The slab preflight does not inspect the PCS pointer. The old free enters
    // free_to_pcs and fails there, after the replacement copy has completed.
    state.cache_sheaves[small_id as usize].percpu[0].main = SHEAF_NONE;
    let result = krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL);
    assert_eq!(result, Err(SlabError::SheafIdInvalid(SHEAF_NONE)));

    let pending = pending_krealloc(&state).expect("old-free ownership record");
    assert_eq!(pending.old, p);
    assert_eq!(pending.replacement, new);
    assert_eq!(pending.stage, KreallocPendingStage::OldFreeStarted);
    assert_eq!(
        pending.original_error,
        SlabError::SheafIdInvalid(SHEAF_NONE)
    );
    assert_eq!(pending.cleanup_error, None);
    let mut old = [0u8; 64];
    slabmem::read_into(&model, p, &mut old).unwrap();
    assert!(old.iter().all(|&b| b == 0xAB));
    assert_eq!(state.sheaf_pool.get(big_main).unwrap().size, 0);

    // The free was entered, so a retry must not guess whether its sheaf or
    // slab transition committed. Both identities remain in the pending record.
    assert_eq!(
        krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL),
        Err(SlabError::KreallocPending(p, new))
    );
    assert_eq!(
        pending_krealloc(&state)
            .expect("record survives rejected retry")
            .stage,
        KreallocPendingStage::OldFreeStarted
    );
    assert_eq!(state.sheaf_pool.get(big_main).unwrap().size, 0);

    // Explicit recovery is separate from a blind retry. In this fixture the
    // error happened before the old object was pushed, so restoring its PCS
    // pointer and releasing both recorded objects is a valid next consumer.
    let recovered = take_pending_krealloc(&mut state).expect("ownership record");
    assert_eq!(recovered.old, p);
    assert_eq!(recovered.replacement, new);
    state.cache_sheaves[small_id as usize].percpu[0].main = small_main;
    let small_cache = slabmem::cache_id(&model, p >> 12).unwrap();
    let big_cache = slabmem::cache_id(&model, new >> 12).unwrap();
    slub::large::kfree(&mut state, &mut model, &zonelist, big_cache, new).unwrap();
    slub::large::kfree(&mut state, &mut model, &zonelist, small_cache, p).unwrap();
    let reused = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("allocation after explicit recovery");
    assert_eq!(reused, p);
}

#[test]
fn krealloc_large_old_free_preflight_preserves_state_and_retries() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 5, MIGRATE_UNMOVABLE as usize, 2112)
        .unwrap();
    let zonelist = [ZONE_DMA];
    let old = kmalloc(&mut state, &mut model, &zonelist, 9000, GFP_KERNEL)
        .unwrap()
        .expect("old large allocation");
    let old_order = state.large_kmalloc.order_at(old >> 12).unwrap();
    let old_span = (slub::geometry::PAGE_SIZE as usize) << old_order;
    let pattern = (0..old_span).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    model.page_data.write_bytes(old, &pattern).unwrap();
    let old_base = old >> 12;
    let charge_before = state.vmstat.unreclaimable_b;
    let ranges_before = state.large_kmalloc;

    // The old large range is recorded, but its zone cannot be returned to the
    // buddy. The preflight must reject this before allocating the order-5
    // replacement or changing the old range and charge.
    model.zones[ZONE_DMA].initialized = false;
    let result = krealloc(&mut state, &mut model, &zonelist, old, 70000, GFP_KERNEL);
    assert!(matches!(result, Err(SlabError::Buddy(_))));
    assert_eq!(state.large_kmalloc.len(), ranges_before.len());
    for i in 0..ranges_before.len() {
        assert_eq!(state.large_kmalloc.range_at(i), ranges_before.range_at(i));
    }
    assert_eq!(state.vmstat.unreclaimable_b, charge_before);
    assert!(model.pfn_in_buddy(2112).unwrap());
    let mut old_bytes = vec![0u8; old_span];
    model.page_data.read_bytes(old, &mut old_bytes).unwrap();
    assert_eq!(old_bytes, pattern);

    model.zones[ZONE_DMA].initialized = true;
    let new = krealloc(&mut state, &mut model, &zonelist, old, 70000, GFP_KERNEL)
        .unwrap()
        .expect("large growth after buddy preflight repair");
    assert_ne!(new, old);
    assert!(!state.large_kmalloc.contains(old_base));
    assert!(state.large_kmalloc.contains(new >> 12));
    let mut copied = vec![0u8; old_span];
    model.page_data.read_bytes(new, &mut copied).unwrap();
    assert_eq!(copied, pattern);
}

#[test]
fn krealloc_started_cleanup_failure_retains_dual_errors() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    setup(&mut state, &mut model);
    let zonelist = [ZONE_DMA];
    let p = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("old allocation");
    slabmem::write_bytes(&mut model, p, &[0xAB; 64]).unwrap();

    let big_id = state.kmalloc_maps.caches[KmallocCacheType::Normal as usize][13];
    let big_main = state.cache_sheaves[big_id as usize].percpu[0].main;
    let new = {
        let sheaf = state.sheaf_pool.get(big_main).unwrap();
        assert_eq!(sheaf.size, 1);
        sheaf.objects[0]
    };
    let big_base = new >> 12;
    // Force the replacement through the slow free path. Its preflight passes,
    // but the empty backing window makes the actual freepointer write fail.
    slabmem::set_pfmemalloc(&mut model, big_base).unwrap();
    let original_window = core::mem::replace(
        &mut model.page_data,
        buddy::PageData::new(0, Box::leak(vec![0u8; 0].into_boxed_slice())),
    );
    let result = krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL);
    model.page_data = original_window;
    match result {
        Err(SlabError::BackingOutOfRange(addr, 8)) => assert_ne!(addr, p),
        other => panic!("expected replacement cleanup error, got {other:?}"),
    }

    let pending = pending_krealloc(&state).expect("dual-error ownership record");
    assert_eq!(pending.old, p);
    assert_eq!(pending.replacement, new);
    assert_eq!(
        pending.stage,
        KreallocPendingStage::Cleanup { started: true }
    );
    assert_eq!(pending.original_error, SlabError::BackingOutOfRange(p, 128));
    assert!(matches!(
        pending.cleanup_error,
        Some(SlabError::BackingOutOfRange(..))
    ));
    assert_eq!(
        krealloc(&mut state, &mut model, &zonelist, p, 8192, GFP_KERNEL),
        Err(SlabError::KreallocPending(p, new))
    );

    // Recover explicitly after restoring the backing and fast-path precondition.
    let recovered = take_pending_krealloc(&mut state).expect("dual-error record");
    assert_eq!(
        recovered.original_error,
        SlabError::BackingOutOfRange(p, 128)
    );
    slabmem::clear_pfmemalloc(&mut model, big_base).unwrap();
    let small_cache = slabmem::cache_id(&model, p >> 12).unwrap();
    let big_cache = slabmem::cache_id(&model, new >> 12).unwrap();
    slub::large::kfree(&mut state, &mut model, &zonelist, big_cache, new).unwrap();
    slub::large::kfree(&mut state, &mut model, &zonelist, small_cache, p).unwrap();
    let reused = kmalloc(&mut state, &mut model, &zonelist, 64, GFP_KERNEL)
        .unwrap()
        .expect("allocation after dual-error recovery");
    assert_eq!(reused, p);
}
