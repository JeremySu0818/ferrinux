// SPDX-License-Identifier: GPL-2.0-only
//! `kmem_cache_zalloc` / `kmem_cache_alloc_node` /
//! `__kmem_cache_do_shrink` pins (mm/slub.c:5065, 8460):
//! empty slabs discard, nearly-full slabs promote to the
//! partial-list head, and the shrink return value tracks
//! remaining slabs.

use buddy::{
    zone_spans, BuddyObjModel, MemmapSpan, PageArena, SectionTable, MIGRATE_UNMOVABLE,
    NR_SECTION_ROOTS, PAGES_PER_SECTION, SECTION_MAP_SIZE, ZONE_DMA,
};
use memblock::RegionList;
use slub::cache::KmemCache;
use slub::geometry::{KmemCacheOrderObjects, OO_SHIFT};
use slub::gfp;
use slub::sheaf::{new_slab, SlubState, GFP_KERNEL};
use slub::shrink::{
    __kmem_cache_do_shrink, kmem_cache_alloc_node, kmem_cache_shrink, kmem_cache_zalloc,
};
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

fn test_cache(name: &'static str) -> KmemCache {
    let mut c = KmemCache::new_zero();
    c.name = name;
    c.object_size = 64;
    c.size = 64;
    c.allocflags = gfp::GFP_COMP;
    c.oo = oo(0, 64);
    c.min = oo(0, 64);
    c.sheaf_capacity = 4;
    c
}

/// Create a slab at `base_pfn` and take `take` objects.
fn make_slab(state: &mut SlubState, model: &mut Model, cache_id: u32, base_pfn: u64, take: u32) {
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, base_pfn)
        .unwrap();
    let zonelist = [ZONE_DMA];
    let slab = new_slab(
        state,
        model,
        &zonelist,
        cache_id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("seeded slab");
    assert_eq!(slab.base_pfn, base_pfn);
    if take > 0 {
        let mut out = vec![0u64; take as usize];
        let s = *state.registry.get(cache_id).unwrap();
        alloc_from_new_slab(
            &mut *model,
            &mut state.node_lists[cache_id as usize],
            &s,
            base_pfn,
            &mut out,
            take,
        )
        .unwrap();
    } else {
        // A fresh slab: mark it partial with its accounting.
        let idx = base_pfn;
        slabmem::set_on_partial(&mut *model, idx, true).unwrap();
        state.node_lists[cache_id as usize].inc_slabs(64);
    }
}

#[test]
fn do_shrink_discards_empty_and_promotes() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let a = state.registry.insert(test_cache("shrink-a")).unwrap();
    state.barns[a as usize].allocated = true;
    // A: empty (free 64), B: free 1, C: free 4, D: free 54.
    make_slab(&mut state, &mut model, a, 3000, 0);
    make_slab(&mut state, &mut model, a, 3001, 63);
    make_slab(&mut state, &mut model, a, 3002, 60);
    make_slab(&mut state, &mut model, a, 3003, 10);
    // The chain after the takes: [3003, 3002, 3001] (each
    // alloc_from_new_slab's own ADD_TO_HEAD); the empty A joins at the
    // TAIL (the retired rebuild_partial is gone — B4b).
    state.node_lists[a as usize]
        .add_partial_tail(&mut model, 3000)
        .unwrap();
    assert_eq!(state.node_lists[a as usize].nr_slabs, 4);

    let zonelist = [ZONE_DMA];
    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &zonelist, a).unwrap(),
        1
    );
    // Empty A discarded; B (free 1) then C (free 4) promoted
    // to the head, most-full first; D keeps its place.
    let lists = &state.node_lists[a as usize];
    assert_eq!(lists.partial_len(), 3);
    assert_eq!(lists.partial_at(&model, 0).unwrap(), 3001);
    assert_eq!(lists.partial_at(&model, 1).unwrap(), 3002);
    assert_eq!(lists.partial_at(&model, 2).unwrap(), 3003);
    assert!(!slabmem::is_slab(&model, 3000), "empty slab freed");
    assert_eq!(lists.nr_slabs, 3);
    assert_eq!(lists.total_objects, 3 * 64);
}

#[test]
fn do_shrink_all_empty_returns_zero() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let a = state.registry.insert(test_cache("shrink-empty")).unwrap();
    make_slab(&mut state, &mut model, a, 3010, 0);
    state.node_lists[a as usize]
        .add_partial(&mut model, 3010)
        .unwrap();
    let zonelist = [ZONE_DMA];
    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &zonelist, a).unwrap(),
        0
    );
    assert!(slab_count(&model) == 0);
    assert_eq!(state.node_lists[a as usize].nr_slabs, 0);
}

#[test]
fn do_shrink_full_slab_on_partial_fails_loud() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let a = state.registry.insert(test_cache("shrink-full")).unwrap();
    // Take every object: free == 0 on the partial list.
    make_slab(&mut state, &mut model, a, 3020, 64);
    state.node_lists[a as usize]
        .add_partial(&mut model, 3020)
        .unwrap();
    let zonelist = [ZONE_DMA];
    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &zonelist, a),
        Err(SlabError::ShrinkFullSlabOnPartial(3020))
    );
}

#[test]
fn kmem_cache_zalloc_zeroes_and_alloc_node() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let a = state.registry.insert(test_cache("shrink-z")).unwrap();
    state.barns[a as usize].allocated = true;
    // Prefill the main sheaf from a real slab.
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 3030)
        .unwrap();
    let zonelist = [ZONE_DMA];
    let slab = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        a,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("seeded slab");
    let mut out = [0u64; 1];
    let s = *state.registry.get(a).unwrap();
    alloc_from_new_slab(
        &mut model,
        &mut state.node_lists[a as usize],
        &s,
        slab.base_pfn,
        &mut out,
        1,
    )
    .unwrap();
    let main = state.sheaf_pool.alloc(a, 4).unwrap();
    let sheaf = state.sheaf_pool.get_mut(main).unwrap();
    sheaf.objects[0] = out[0];
    sheaf.size = 1;
    state.cache_sheaves[a as usize].percpu[0].main = main;

    // Stamp the object, free it, then zalloc re-takes it zeroed.
    slabmem::write_bytes(&mut model, out[0], &[0xFF; 64]).unwrap();
    slub::free::kmem_cache_free(&mut state, &mut model, &zonelist, a, out[0]).unwrap();
    let q = kmem_cache_zalloc(&mut state, &mut model, &zonelist, a, GFP_KERNEL)
        .unwrap()
        .expect("zalloc");
    assert_eq!(q, out[0]);
    let mut buf = [0xFFu8; 64];
    slabmem::read_into(&model, q, &mut buf).unwrap();
    assert!(buf.iter().all(|&b| b == 0));

    // alloc_node on the BSP node works; a bad node fails loud.
    let r = kmem_cache_alloc_node(&mut state, &mut model, &zonelist, a, GFP_KERNEL, 0);
    assert!(r.unwrap().is_some(), "the alloc succeeded");
    assert_eq!(
        kmem_cache_alloc_node(&mut state, &mut model, &zonelist, a, GFP_KERNEL, 5),
        Err(SlabError::UnexpectedNode(5))
    );
    let _ = r;
}

#[test]
fn kmem_cache_zalloc_full_object_failure_and_retry() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let mut cache = test_cache("shrink-z128");
    cache.object_size = 128;
    cache.size = 128;
    cache.oo = oo(1, 32);
    cache.min = cache.oo;
    let a = state.registry.insert(cache).unwrap();
    state.barns[a as usize].allocated = true;
    model
        .oracle_seed_buddy_block(ZONE_DMA, 1, MIGRATE_UNMOVABLE as usize, 3030)
        .unwrap();
    let zonelist = [ZONE_DMA];
    let slab = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        a,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("seeded slab");
    assert_eq!(slab.base_pfn, 3030);
    let mut out = [0u64; 1];
    let s = *state.registry.get(a).unwrap();
    alloc_from_new_slab(
        &mut model,
        &mut state.node_lists[a as usize],
        &s,
        slab.base_pfn,
        &mut out,
        1,
    )
    .unwrap();
    let main = state.sheaf_pool.alloc(a, 4).unwrap();
    let sheaf = state.sheaf_pool.get_mut(main).unwrap();
    sheaf.objects[0] = out[0];
    sheaf.size = 1;
    state.cache_sheaves[a as usize].percpu[0].main = main;

    let p = out[0];
    slabmem::write_bytes(&mut model, p, &[0xA5; 128]).unwrap();
    slub::free::kmem_cache_free(&mut state, &mut model, &zonelist, a, p).unwrap();
    let inuse_before = slabmem::inuse(&model, p >> 12).unwrap();
    let mut before = [0u8; 128];
    slabmem::read_into(&model, p, &mut before).unwrap();
    let short_len = p as usize + 64;
    let original_window = core::mem::replace(
        &mut model.page_data,
        buddy::PageData::new(0, Box::leak(vec![0u8; short_len].into_boxed_slice())),
    );
    let result = kmem_cache_zalloc(&mut state, &mut model, &zonelist, a, GFP_KERNEL);
    model.page_data = original_window;
    assert_eq!(result, Err(SlabError::BackingOutOfRange(p, 128)));
    assert_eq!(slabmem::inuse(&model, p >> 12).unwrap(), inuse_before);
    let mut after = [0u8; 128];
    slabmem::read_into(&model, p, &mut after).unwrap();
    assert_eq!(after, before, "cleanup must not leave a partial zeroing");

    let q = kmem_cache_zalloc(&mut state, &mut model, &zonelist, a, GFP_KERNEL)
        .unwrap()
        .expect("retry after repair");
    assert_eq!(q, p);
    let mut buf = [0xA5u8; 128];
    slabmem::read_into(&model, q, &mut buf).unwrap();
    assert!(buf.iter().all(|&b| b == 0));
}

#[test]
fn kmem_cache_shrink_flushes_then_shrinks() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let a = state.registry.insert(test_cache("shrink-all")).unwrap();
    state.barns[a as usize].allocated = true;
    let main = state.sheaf_pool.alloc(a, 4).unwrap();
    state.cache_sheaves[a as usize].percpu[0].main = main;
    make_slab(&mut state, &mut model, a, 3040, 0);
    state.node_lists[a as usize]
        .add_partial(&mut model, 3040)
        .unwrap();
    let zonelist = [ZONE_DMA];
    assert_eq!(
        kmem_cache_shrink(&mut state, &mut model, &zonelist, a).unwrap(),
        0
    );
    assert!(slab_count(&model) == 0);
}

#[test]
fn shrink_defers_typesafe_pages_at_queue_capacity() {
    use slub::rcu::{synchronize_rcu, RcuKind, RCU_QUEUE_CAP};
    for full in [false, true] {
        let mut model = seeded_model();
        let mut state = SlubState::new();
        let mut cache = test_cache("shrink-rcu");
        cache.flags |= slub::cache::SLAB_TYPESAFE_BY_RCU;
        let id = state.registry.insert(cache).unwrap();
        make_slab(&mut state, &mut model, id, 3050, 0);
        state.node_lists[id as usize]
            .add_partial(&mut model, 3050)
            .unwrap();
        let idx = 3050;
        let charge = state.vmstat.unreclaimable_b;
        assert_ne!(charge, 0);
        if full {
            for _ in 0..RCU_QUEUE_CAP {
                let sheaf = state.sheaf_pool.alloc(id, 4).unwrap();
                state.rcu.call_rcu(RcuKind::SheafNoBarn(sheaf, id)).unwrap();
            }
        }
        assert_eq!(
            __kmem_cache_do_shrink(&mut state, &mut model, &[ZONE_DMA], id),
            Ok(0)
        );
        assert_eq!(
            state.rcu.pending_len(),
            if full { RCU_QUEUE_CAP + 1 } else { 1 }
        );
        assert_eq!(state.vmstat.unreclaimable_b, charge);
        assert!(!slabmem::on_partial(&model, idx).unwrap());
        assert_eq!(state.node_lists[id as usize].nr_slabs, 0);
        while state.rcu.pending_len() != 0 {
            synchronize_rcu(&mut state, &mut model, &[ZONE_DMA]).unwrap();
        }
        assert!(slab_count(&model) == 0);
        assert_eq!(state.vmstat.unreclaimable_b, 0);
    }
}

#[test]
fn shrink_full_queue_preserves_all_discard_continuations() {
    use slub::rcu::{synchronize_rcu, RcuKind, RCU_QUEUE_CAP};
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let mut cache = test_cache("shrink-rcu-multiple");
    cache.flags |= slub::cache::SLAB_TYPESAFE_BY_RCU;
    let id = state.registry.insert(cache).unwrap();
    let pfns = [3070, 3071, 3072];
    for pfn in pfns {
        make_slab(&mut state, &mut model, id, pfn, 0);
        state.node_lists[id as usize]
            .add_partial(&mut model, pfn)
            .unwrap();
    }
    for _ in 0..RCU_QUEUE_CAP {
        let sheaf = state.sheaf_pool.alloc(id, 4).unwrap();
        state.rcu.call_rcu(RcuKind::SheafNoBarn(sheaf, id)).unwrap();
    }
    let charge = state.vmstat.unreclaimable_b;

    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Ok(0)
    );
    assert_eq!(state.node_lists[id as usize].nr_slabs, 0);
    assert_eq!(state.rcu.pending_len(), RCU_QUEUE_CAP + pfns.len());
    assert_eq!(state.vmstat.unreclaimable_b, charge);
    let pending = state
        .rcu
        .pending(&model)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let expected: Vec<_> = pfns
        .iter()
        .map(|&pfn| (RcuKind::Slab(pfn, id), 1))
        .collect();
    assert_eq!(&pending[pending.len() - pfns.len()..], &expected);
    for pfn in pfns {
        assert!(slabmem::is_slab(&model, pfn));
        assert!(!slabmem::on_partial(&model, pfn).unwrap());
    }

    while state.rcu.pending_len() != 0 {
        synchronize_rcu(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    }
    assert_eq!(slab_count(&model), 0);
    assert_eq!(state.vmstat.unreclaimable_b, 0);
    for pfn in pfns {
        assert!(!slabmem::is_slab(&model, pfn));
    }
}

#[test]
fn shrink_barn_flush_uses_the_same_typesafe_discard_gate() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let mut cache = test_cache("shrink-barn-rcu");
    cache.flags |= slub::cache::SLAB_TYPESAFE_BY_RCU;
    cache.min_partial = 0;
    let id = state.registry.insert(cache).unwrap();
    make_slab(&mut state, &mut model, id, 3060, 1);
    let sheaf = state.sheaf_pool.alloc(id, 4).unwrap();
    let entry = state.sheaf_pool.get_mut(sheaf).unwrap();
    entry.objects[0] = slub::slab::slab_address(3060);
    entry.size = 1;
    state.barns[id as usize].allocated = true;
    state.barns[id as usize].sheaf_partial = sheaf;
    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Ok(0)
    );
    assert_eq!(state.rcu.pending_len(), 1);
    assert!(slabmem::is_slab(&model, 3060));
    slub::rcu::synchronize_rcu(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    assert!(slab_count(&model) == 0);
}

#[test]
fn shrink_discard_reverses_the_partial_walk() {
    use slub::rcu::RcuKind;
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let mut cache = test_cache("discard-order");
    cache.sheaf_capacity = 0;
    cache.flags |= slub::cache::SLAB_TYPESAFE_BY_RCU;
    let id = state.registry.insert(cache).unwrap();
    for pfn in [3050, 3051] {
        make_slab(&mut state, &mut model, id, pfn, 0);
        state.node_lists[id as usize]
            .add_partial(&mut model, pfn)
            .unwrap();
    }
    assert_eq!(state.node_lists[id as usize].partial_head(), 3051);
    kmem_cache_shrink(&mut state, &mut model, &[ZONE_DMA], id).unwrap();
    assert_eq!(
        state.rcu.pending_slice(),
        &[
            Some((RcuKind::Slab(3050, id), 1)),
            Some((RcuKind::Slab(3051, id), 1))
        ]
    );
}

#[test]
fn offline_promotes_sheafless_partials() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let mut cache = test_cache("offline");
    cache.sheaf_capacity = 0;
    let a = state.registry.insert(cache).unwrap();
    make_slab(&mut state, &mut model, a, 3001, 63);
    make_slab(&mut state, &mut model, a, 3002, 60);
    assert_eq!(
        state.node_lists[a as usize].partial_at(&model, 0).unwrap(),
        3002
    );
    assert_eq!(
        slub::flush::slab_mem_going_offline_callback(&mut state, &mut model, &[ZONE_DMA]),
        Ok(0)
    );
    let lists = &state.node_lists[a as usize];
    assert_eq!(lists.partial_at(&model, 0).unwrap(), 3001);
    assert_eq!(lists.partial_at(&model, 1).unwrap(), 3002);
}

#[test]
fn shrink_defer_error_preserves_partial_surgery() {
    use slub::rcu::{free_slab_deferred, RcuKind, RCU_QUEUE_CAP};

    let mut model = seeded_model();
    let mut state = SlubState::new();
    let mut cache = test_cache("shrink-rcu-error");
    cache.flags |= slub::cache::SLAB_TYPESAFE_BY_RCU;
    let id = state.registry.insert(cache).unwrap();
    let zonelist = [ZONE_DMA];

    make_slab(&mut state, &mut model, id, 3080, 0);
    state.node_lists[id as usize]
        .add_partial(&mut model, 3080)
        .unwrap();
    state.node_lists[id as usize]
        .remove_partial(&mut model, 3080)
        .unwrap();
    state.node_lists[id as usize].dec_slabs(64);
    for _ in 0..RCU_QUEUE_CAP {
        let sheaf = state.sheaf_pool.alloc(id, 4).unwrap();
        state.rcu.call_rcu(RcuKind::SheafNoBarn(sheaf, id)).unwrap();
    }
    free_slab_deferred(&mut state, &mut model, id, 3080).unwrap();
    model.memmap.page_mut(3080).unwrap().set_page_type(0);

    for pfn in [3081, 3082] {
        make_slab(&mut state, &mut model, id, pfn, 0);
        state.node_lists[id as usize]
            .add_partial(&mut model, pfn)
            .unwrap();
    }
    let result = __kmem_cache_do_shrink(&mut state, &mut model, &zonelist, id);
    assert_eq!(result, Err(SlabError::SlabNotFound(3080)));
    assert_eq!(state.node_lists[id as usize].nr_slabs, 2);
    assert_eq!(state.node_lists[id as usize].total_objects, 128);
    assert_eq!(state.node_lists[id as usize].partial_len(), 2);
    assert!(slabmem::on_partial(&model, 3081).unwrap());
    assert!(slabmem::on_partial(&model, 3082).unwrap());
    assert_eq!(state.rcu.pending_len(), RCU_QUEUE_CAP + 1);

    model
        .memmap
        .page_mut(3080)
        .unwrap()
        .set_page_type(buddy::PGTY_SLAB);
    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &zonelist, id),
        Ok(0)
    );
    assert_eq!(state.rcu.pending_len(), RCU_QUEUE_CAP + 3);
    while state.rcu.pending_len() != 0 {
        slub::rcu::synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    }
    assert_eq!(slab_count(&model), 0);
    assert_eq!(state.node_lists[id as usize].nr_slabs, 0);
    assert_eq!(state.node_lists[id as usize].total_objects, 0);
}

#[test]
fn barn_shrink_invalid_full_sheaf_preserves_lists() {
    use slub::shrink::barn_shrink;

    let mut model = seeded_model();
    let mut state = SlubState::new();
    let cache = test_cache("barn-invalid-full");
    let id = state.registry.insert(cache).unwrap();
    make_slab(&mut state, &mut model, id, 3060, 1);
    let sheaf = state.sheaf_pool.alloc(id, 4).unwrap();
    let invalid = ZONE_BASE + 900 * 4096;
    {
        let entry = state.sheaf_pool.get_mut(sheaf).unwrap();
        entry.objects[0] = invalid;
        entry.size = 1;
    }
    state.barns[id as usize].allocated = true;
    state.barns[id as usize].put_full_sheaf(sheaf).unwrap();

    let saved = state.barns[id as usize].lock_irqsave().unwrap();
    assert_eq!(
        barn_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Err(SlabError::LocalLockContended)
    );
    assert_eq!(state.barns[id as usize].nr_full(), 1);
    state.barns[id as usize].unlock_irqrestore(saved).unwrap();

    let result = barn_shrink(&mut state, &mut model, &[ZONE_DMA], id);
    assert_eq!(result, Err(SlabError::SlabNotFound(invalid)));
    assert_eq!(state.barns[id as usize].nr_full(), 1);
    assert_eq!(state.barns[id as usize].nr_empty(), 0);
    assert_eq!(
        state.barns[id as usize].sheaf_partial,
        slub::sheaf::SHEAF_NONE
    );
    assert_eq!(state.sheaf_pool.get(sheaf).unwrap().size, 1);
    assert_eq!(state.sheaf_pool.get(sheaf).unwrap().objects[0], invalid);

    state.sheaf_pool.get_mut(sheaf).unwrap().objects[0] = slub::slab::slab_address(3060);
    assert_eq!(barn_shrink(&mut state, &mut model, &[ZONE_DMA], id), Ok(()));
    assert_eq!(state.barns[id as usize].nr_full(), 0);
    assert!(state.sheaf_pool.get(sheaf).is_err());
}

#[test]
fn barn_shrink_charged_object_failures_preserve_lists() {
    use slub::shrink::barn_shrink;

    let mut model = seeded_model();
    let mut state = SlubState::new();
    let id = state.registry.insert(test_cache("barn-charged")).unwrap();
    let other = state
        .registry
        .insert(test_cache("barn-charged-other"))
        .unwrap();
    make_slab(&mut state, &mut model, id, 3060, 1);
    let charged = slub::slab::slab_address(3060);
    let main = state.sheaf_pool.alloc(id, 4).unwrap();
    state.cache_sheaves[id as usize].percpu[0].main = main;
    let sheaf = state.sheaf_pool.alloc(id, 4).unwrap();
    {
        let entry = state.sheaf_pool.get_mut(sheaf).unwrap();
        entry.charged_obj = charged;
        entry.mem_cache_id = other;
        entry.size = 0;
    }
    state.barns[id as usize].allocated = true;
    state.barns[id as usize].put_full_sheaf(sheaf).unwrap();

    assert_eq!(
        barn_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Err(SlabError::ObjectCacheMismatch(charged, other, id))
    );
    assert_eq!(state.barns[id as usize].nr_full(), 1);
    assert_eq!(state.barns[id as usize].nr_empty(), 0);
    assert_eq!(state.sheaf_pool.get(sheaf).unwrap().charged_obj, charged);

    let invalid = ZONE_BASE + 901 * 4096;
    {
        let entry = state.sheaf_pool.get_mut(sheaf).unwrap();
        entry.charged_obj = invalid;
        entry.mem_cache_id = id;
    }
    assert_eq!(
        barn_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Err(SlabError::SlabNotFound(invalid))
    );
    assert_eq!(state.barns[id as usize].nr_full(), 1);
    assert_eq!(state.barns[id as usize].nr_empty(), 0);
    assert_eq!(state.sheaf_pool.get(sheaf).unwrap().charged_obj, invalid);

    {
        let entry = state.sheaf_pool.get_mut(sheaf).unwrap();
        entry.charged_obj = charged;
        entry.mem_cache_id = id;
    }
    assert_eq!(barn_shrink(&mut state, &mut model, &[ZONE_DMA], id), Ok(()));
    assert_eq!(state.barns[id as usize].nr_full(), 0);
    assert!(state.sheaf_pool.get(sheaf).is_err());
    // The fast free transfers ownership to the real main sheaf; the slab's
    // inuse accounting stays unchanged until that sheaf is flushed.
    assert_eq!(slabmem::inuse(&model, 3060).unwrap(), 1);
    let main_entry = state.sheaf_pool.get(main).unwrap();
    assert_eq!(main_entry.size, 1);
    assert_eq!(main_entry.objects[0], charged);

    assert_eq!(barn_shrink(&mut state, &mut model, &[ZONE_DMA], id), Ok(()));
    assert_eq!(state.sheaf_pool.get(main).unwrap().size, 1);
    assert_eq!(state.sheaf_pool.get(main).unwrap().objects[0], charged);
}

#[test]
fn shrink_immediate_zone_failure_preserves_partial_surgery() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let id = state
        .registry
        .insert(test_cache("shrink-immediate-zone"))
        .unwrap();
    make_slab(&mut state, &mut model, id, 3060, 0);
    state.node_lists[id as usize]
        .add_partial(&mut model, 3060)
        .unwrap();
    model.zones[ZONE_DMA].initialized = false;
    let zonelist = [ZONE_DMA];

    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &zonelist, id),
        Err(SlabError::Buddy(buddy::BuddyObjError::ZoneUninitialized {
            zone: ZONE_DMA
        }))
    );
    assert_eq!(state.node_lists[id as usize].nr_slabs, 1);
    assert_eq!(state.node_lists[id as usize].total_objects, 64);
    assert_eq!(state.node_lists[id as usize].partial_len(), 1);
    assert!(slabmem::on_partial(&model, 3060).unwrap());
    assert!(slabmem::is_slab(&model, 3060));
    assert_eq!(state.vmstat.unreclaimable_b, 4096);

    model.zones[ZONE_DMA].initialized = true;
    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &zonelist, id),
        Ok(0)
    );
    assert_eq!(slab_count(&model), 0);
    assert_eq!(state.node_lists[id as usize].nr_slabs, 0);
    assert_eq!(state.node_lists[id as usize].total_objects, 0);
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}

#[test]
fn shrink_deferred_order_failure_preserves_partial_surgery() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let mut cache = test_cache("shrink-deferred-order");
    cache.flags |= slub::cache::SLAB_TYPESAFE_BY_RCU;
    let id = state.registry.insert(cache).unwrap();
    make_slab(&mut state, &mut model, id, 3060, 0);
    state.node_lists[id as usize]
        .add_partial(&mut model, 3060)
        .unwrap();
    let head_flags = model.memmap.page(3060).unwrap().flags;
    let second_flags = model.memmap.page(3061).unwrap().flags;
    model.memmap.page_mut(3060).unwrap().flags |= buddy::PG_HEAD;
    let second = model.memmap.page_mut(3061).unwrap();
    second.flags = (second.flags & !0xff) | (buddy::free::MAX_PAGE_ORDER as u64 + 1);

    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Err(SlabError::Buddy(buddy::BuddyObjError::OrderRange {
            order: buddy::free::MAX_PAGE_ORDER + 1
        }))
    );
    assert_eq!(state.node_lists[id as usize].nr_slabs, 1);
    assert_eq!(state.node_lists[id as usize].total_objects, 64);
    assert_eq!(state.node_lists[id as usize].partial_len(), 1);
    assert!(slabmem::on_partial(&model, 3060).unwrap());
    assert!(slabmem::is_slab(&model, 3060));
    assert_eq!(state.vmstat.unreclaimable_b, 4096);
    assert_eq!(state.rcu.pending_len(), 0);

    model.memmap.page_mut(3060).unwrap().flags = head_flags;
    model.memmap.page_mut(3061).unwrap().flags = second_flags;
    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Ok(0)
    );
    assert_eq!(state.rcu.pending_len(), 1);
    slub::rcu::synchronize_rcu(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    assert!(!slabmem::is_slab(&model, 3060));
    assert_eq!(state.node_lists[id as usize].nr_slabs, 0);
    assert_eq!(state.node_lists[id as usize].total_objects, 0);
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}

#[test]
fn shrink_misaligned_order_preserves_partial_surgery() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let id = state
        .registry
        .insert(test_cache("shrink-misaligned-order"))
        .unwrap();
    make_slab(&mut state, &mut model, id, 3061, 0);
    state.node_lists[id as usize]
        .add_partial(&mut model, 3061)
        .unwrap();
    let head_flags = model.memmap.page(3061).unwrap().flags;
    let second_flags = model.memmap.page(3062).unwrap().flags;
    model.memmap.page_mut(3061).unwrap().flags |= buddy::PG_HEAD;
    let second = model.memmap.page_mut(3062).unwrap();
    second.flags = (second.flags & !0xff) | 1;

    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Err(SlabError::Buddy(buddy::BuddyObjError::MisalignedFree {
            pfn: 3061,
            order: 1
        }))
    );
    assert!(slabmem::is_slab(&model, 3061));
    assert_eq!(state.node_lists[id as usize].nr_slabs, 1);
    assert_eq!(state.node_lists[id as usize].total_objects, 64);
    assert_eq!(state.node_lists[id as usize].partial_len(), 1);
    assert_eq!(state.vmstat.unreclaimable_b, 4096);

    model.memmap.page_mut(3061).unwrap().flags = head_flags;
    model.memmap.page_mut(3062).unwrap().flags = second_flags;
    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Ok(0)
    );
    assert!(!slabmem::is_slab(&model, 3061));
    assert_eq!(state.node_lists[id as usize].nr_slabs, 0);
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}

#[test]
fn shrink_bad_range_preserves_partial_surgery() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let id = state
        .registry
        .insert(test_cache("shrink-bad-range"))
        .unwrap();
    make_slab(&mut state, &mut model, id, 3060, 0);
    state.node_lists[id as usize]
        .add_partial(&mut model, 3060)
        .unwrap();
    let zone_start = model.zones[ZONE_DMA].zone_start_pfn;
    model.zones[ZONE_DMA].zone_start_pfn = 3061;

    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Err(SlabError::Buddy(buddy::BuddyObjError::BadRange {
            pfn: 3060,
            zone: ZONE_DMA
        }))
    );
    assert!(slabmem::is_slab(&model, 3060));
    assert_eq!(state.node_lists[id as usize].nr_slabs, 1);
    assert_eq!(state.node_lists[id as usize].total_objects, 64);
    assert_eq!(state.node_lists[id as usize].partial_len(), 1);
    assert!(slabmem::on_partial(&model, 3060).unwrap());
    assert_eq!(state.vmstat.unreclaimable_b, 4096);

    model.zones[ZONE_DMA].zone_start_pfn = zone_start;
    assert_eq!(
        __kmem_cache_do_shrink(&mut state, &mut model, &[ZONE_DMA], id),
        Ok(0)
    );
    assert!(!slabmem::is_slab(&model, 3060));
    assert_eq!(state.node_lists[id as usize].nr_slabs, 0);
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}
