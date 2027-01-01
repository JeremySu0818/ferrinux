// SPDX-License-Identifier: GPL-2.0-only
//! Shared node-partial collection and slow-free ownership.
//!
//! The fixture keeps the page setup small and independent from the page-heavy
//! sheaf suite.  Two CPUs own distinct main-sheaf objects while a third
//! operation collects a two-slab prefix and a fourth slow-frees a full slab.

use buddy::{
    zone_spans, BuddyObjModel, MemmapSpan, PageArena, SectionTable, MIGRATE_UNMOVABLE,
    NR_SECTION_ROOTS, ZONE_DMA,
};
use memblock::RegionList;
use slub::cache::KmemCache;
use slub::geometry::{KmemCacheOrderObjects, OO_SHIFT};
use slub::gfp;
use slub::shared::SharedSlub;
use slub::sheaf::{
    get_from_partial_node, new_slab, PartialBulkContext, SlubState, GFP_KERNEL, SHEAF_NONE,
};
use slub::slab::{alloc_from_new_slab, object_address, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};
use slub::slabmem;
use std::sync::{Arc, Barrier};

type Model = BuddyObjModel<'static>;
const ZONE_BASE: u64 = 0x3000_0000_0000;
const ZONELIST: [usize; 1] = [ZONE_DMA];

fn page_window() -> buddy::PageData<'static> {
    buddy::PageData::new(0, Box::leak(vec![0u8; 16 << 20].into_boxed_slice()))
}

fn sparse_backing(memory: &RegionList) -> SectionTable<'static> {
    let roots = Box::leak(vec![0u64; NR_SECTION_ROOTS].into_boxed_slice());
    let memmaps = Box::leak(vec![MemmapSpan::ZERO; 64].into_boxed_slice());
    let mut alloc = |size: u64, align: u64, _min: u64| -> u64 {
        assert!(align.is_power_of_two());
        let len = usize::try_from(size.checked_add(align - 1).unwrap()).unwrap();
        let backing = Box::leak(vec![0u8; len].into_boxed_slice());
        (backing.as_mut_ptr() as u64).next_multiple_of(align)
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
    let mut model = BuddyObjModel::new(ZONE_BASE, arena, page_window(), &spans, false);
    model.memmap_init(&memory, 0x1000).unwrap();
    model
        .memmap_init_reserved_pages(&RegionList::new(), 0x1000)
        .unwrap();
    model
}

fn oo(order: u32, objects: u32) -> KmemCacheOrderObjects {
    KmemCacheOrderObjects {
        x: (order << OO_SHIFT) + objects,
    }
}

fn test_cache() -> KmemCache {
    let mut cache = KmemCache::new_zero();
    cache.name = "smp-partial";
    cache.object_size = 64;
    cache.size = 64;
    cache.allocflags = gfp::GFP_COMP;
    cache.oo = oo(0, 64);
    cache.min = oo(0, 64);
    cache.sheaf_capacity = 4;
    cache
}

fn seed(model: &mut Model, base: u64) {
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, base)
        .unwrap();
}

struct Fixture {
    cache: u32,
    main0: u64,
    main1: u64,
    /// The node list in HEAD order before either shared operation starts.
    partial: [u64; 3],
    cpu_objects: [u64; 2],
    free_base: u64,
    free_object: u64,
}

fn setup() -> (SlubState, Model, Fixture) {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    for base in 1000..=1003 {
        seed(&mut model, base);
    }
    let cache = state.registry.insert(test_cache()).unwrap();
    state.barns[cache as usize].allocated = true;
    state.current_cpu = 1;

    let main0 = state.sheaf_pool.alloc(cache, 4).unwrap();
    let main1 = state.sheaf_pool.alloc(cache, 4).unwrap();
    state.cache_sheaves[cache as usize].percpu[0].main = main0;
    state.cache_sheaves[cache as usize].percpu[1].main = main1;

    let mut partial = [0u64; 3];
    let mut cpu_objects = [0u64; 2];
    for i in 0..partial.len() {
        let slab = new_slab(
            &mut state,
            &mut model,
            &ZONELIST,
            cache,
            0,
            SLAB_ALLOC_DEFAULT,
            NUMA_NO_NODE,
        )
        .unwrap()
        .expect("partial slab");
        let base = slab.base_pfn;
        let cache_snapshot = *state.registry.get(cache).unwrap();
        let mut out = [0u64; 1];
        assert_eq!(
            alloc_from_new_slab(
                &mut model,
                &mut state.node_lists[cache as usize],
                &cache_snapshot,
                base,
                &mut out,
                1,
            )
            .unwrap(),
            1
        );
        partial[i] = base;
        if i < 2 {
            cpu_objects[i] = out[0];
        }
    }

    // A full slab is not initially on the partial list.  pfmemalloc makes the
    // shared free decline the PCS fast path and exercise __slab_free.
    let free_slab = new_slab(
        &mut state,
        &mut model,
        &ZONELIST,
        cache,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("full slab");
    let free_base = free_slab.base_pfn;
    let cache_snapshot = *state.registry.get(cache).unwrap();
    let mut out = [0u64; 64];
    assert_eq!(
        alloc_from_new_slab(
            &mut model,
            &mut state.node_lists[cache as usize],
            &cache_snapshot,
            free_base,
            &mut out,
            64,
        )
        .unwrap(),
        64
    );
    let free_object = out[10];
    slabmem::set_pfmemalloc(&mut model, free_base).unwrap();

    // These objects remain allocated from the slabs; the main sheaves provide
    // independent, distinct allocation identities for the two CPU fast paths.
    {
        let sheaf = state.sheaf_pool.get_mut(main0).unwrap();
        sheaf.objects[0] = cpu_objects[0];
        sheaf.size = 1;
    }
    {
        let sheaf = state.sheaf_pool.get_mut(main1).unwrap();
        sheaf.objects[0] = cpu_objects[1];
        sheaf.size = 1;
    }

    assert_eq!(state.node_lists[cache as usize].partial_len(), 3);
    let node_partial = [
        state.node_lists[cache as usize]
            .partial_at(&model, 0)
            .unwrap(),
        state.node_lists[cache as usize]
            .partial_at(&model, 1)
            .unwrap(),
        state.node_lists[cache as usize]
            .partial_at(&model, 2)
            .unwrap(),
    ];
    assert!(!node_partial.contains(&free_base));
    assert_ne!(cpu_objects[0], cpu_objects[1]);

    (
        state,
        model,
        Fixture {
            cache,
            main0,
            main1,
            partial: node_partial,
            cpu_objects,
            free_base,
            free_object,
        },
    )
}

#[test]
fn shared_partial_prefix_and_slow_free_preserve_ownership() {
    let (state, model, fixture) = setup();
    let shared = Arc::new(SharedSlub::new(state, model));
    let start = Arc::new(Barrier::new(4));
    let cache = fixture.cache;

    let alloc0 = {
        let shared = shared.clone();
        let start = start.clone();
        std::thread::spawn(move || {
            start.wait();
            shared
                .alloc_from_pcs_on_cpu(
                    0,
                    cache,
                    &ZONELIST,
                    GFP_KERNEL,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .unwrap()
                .expect("CPU 0 main-sheaf object")
        })
    };
    let alloc1 = {
        let shared = shared.clone();
        let start = start.clone();
        std::thread::spawn(move || {
            start.wait();
            shared
                .alloc_from_pcs_on_cpu(
                    1,
                    cache,
                    &ZONELIST,
                    GFP_KERNEL,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .unwrap()
                .expect("CPU 1 main-sheaf object")
        })
    };
    let collect = {
        let shared = shared.clone();
        let start = start.clone();
        std::thread::spawn(move || {
            start.wait();
            let mut pc = PartialBulkContext::new();
            let collected = shared
                .get_partial_node_bulk_shared(cache, &mut pc, 0, 126)
                .unwrap();
            (collected, pc)
        })
    };
    let free_object = fixture.free_object;
    let free = {
        let shared = shared.clone();
        let start = start.clone();
        std::thread::spawn(move || {
            start.wait();
            shared
                .kmem_cache_free_on_cpu(1, cache, &ZONELIST, free_object)
                .unwrap();
        })
    };

    assert_eq!(alloc0.join().unwrap(), fixture.cpu_objects[0]);
    assert_eq!(alloc1.join().unwrap(), fixture.cpu_objects[1]);
    let (collected, pc) = collect.join().unwrap();
    free.join().unwrap();

    assert!(collected);
    assert_eq!(pc.len, 2);
    assert_eq!(pc.total_free, 126);
    assert_eq!(pc.first, fixture.partial[0]);
    assert_eq!(pc.last, fixture.partial[1]);

    // The collected chain is [partial[0], partial[1]], with NULL boundaries.
    let null = slabmem::PARTIAL_NULL;
    assert_eq!(
        shared.slab_list_links_on_cpu(cache, pc.first).unwrap(),
        (pc.last, null)
    );
    assert_eq!(
        shared.slab_list_links_on_cpu(cache, pc.last).unwrap(),
        (null, pc.first)
    );
    for base in [fixture.partial[0], fixture.partial[1]] {
        let observation = shared.slab_observation_on_cpu(cache, base).unwrap();
        assert!(!observation.1, "collected slab left SL_partial set");
        assert_eq!(observation.2, 2);
        assert_eq!(observation.3, fixture.partial[2]);
    }

    // Whether the slow free wins or follows collection, it is appended at the
    // tail and the uncollected third slab remains at the node-list head.
    let leftover = fixture.partial[2];
    assert_eq!(
        shared.slab_observation_on_cpu(cache, leftover).unwrap(),
        (1, true, 2, leftover)
    );
    let freed = shared
        .slab_observation_on_cpu(cache, fixture.free_base)
        .unwrap();
    assert_eq!(freed.0, 63);
    assert!(freed.1);
    assert_eq!(freed.2, 2);
    assert_eq!(freed.3, leftover);
    assert_eq!(
        shared.slab_list_links_on_cpu(cache, leftover).unwrap(),
        (fixture.free_base, null)
    );
    assert_eq!(
        shared
            .slab_list_links_on_cpu(cache, fixture.free_base)
            .unwrap(),
        (null, leftover)
    );

    assert_eq!(shared.main_size_on_cpu(cache, 0).unwrap(), 0);
    assert_eq!(shared.main_size_on_cpu(cache, 1).unwrap(), 0);
    assert_eq!(
        shared.percpu_sheaves_on_cpu(cache, 0).unwrap(),
        (fixture.main0, SHEAF_NONE)
    );
    assert_eq!(
        shared.percpu_sheaves_on_cpu(cache, 1).unwrap(),
        (fixture.main1, SHEAF_NONE)
    );
    // Neighboring control: the flags-aware shared form collects the remaining
    // prefix too, leaving no partial members and restoring the node lock.
    let mut remaining = PartialBulkContext::new();
    assert!(shared
        .get_partial_node_bulk_with_flags_shared(cache, &mut remaining, 0, 64, true)
        .unwrap());
    assert_eq!(remaining.len, 2);
    assert_eq!(remaining.total_free, 64);
    assert_eq!(
        shared.slab_observation_on_cpu(cache, leftover).unwrap(),
        (1, false, 0, null)
    );
    assert_eq!(
        shared
            .slab_observation_on_cpu(cache, fixture.free_base)
            .unwrap(),
        (63, false, 0, null)
    );
    assert_eq!(
        shared.node_lock_observation_on_cpu(cache).unwrap(),
        (false, true, 0)
    );
}

#[test]
fn shared_node_refill_returns_leftover_to_partial_tail() {
    let (state, model, fixture) = setup();
    let shared = SharedSlub::new(state, model);
    let cache = fixture.cache;
    let first = fixture.partial[0];
    let second = fixture.partial[1];
    let third = fixture.partial[2];
    let mut p = [0u64; 1];

    assert_eq!(
        shared
            .refill_objects_node_with_flags_shared(cache, &mut p, 1, 1, true)
            .unwrap(),
        1
    );
    assert_eq!(p[0], object_address(first, 64, 1));
    assert_eq!(
        shared.slab_observation_on_cpu(cache, first).unwrap(),
        (2, true, 3, second)
    );
    assert_eq!(shared.slab_observation_on_cpu(cache, second).unwrap().2, 3);
    assert_eq!(shared.slab_observation_on_cpu(cache, third).unwrap().2, 3);

    let null = slabmem::PARTIAL_NULL;
    assert_eq!(
        shared.slab_list_links_on_cpu(cache, second).unwrap(),
        (third, null)
    );
    assert_eq!(
        shared.slab_list_links_on_cpu(cache, third).unwrap(),
        (first, second)
    );
    assert_eq!(
        shared.slab_list_links_on_cpu(cache, first).unwrap(),
        (null, third)
    );

    // The ordinary shared form repeats the operation on the new head and
    // returns its leftover to the tail as well.
    assert_eq!(
        shared
            .refill_objects_node_shared(cache, &mut p, 1, 1)
            .unwrap(),
        1
    );
    assert_eq!(p[0], object_address(second, 64, 1));
    assert_eq!(
        shared.slab_observation_on_cpu(cache, second).unwrap(),
        (2, true, 3, third)
    );
    assert_eq!(
        shared.node_lock_observation_on_cpu(cache).unwrap(),
        (false, true, 0)
    );
}

#[test]
fn shared_refill_conflict_uses_remainder_fallback() {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let run = |free_allocated: bool| {
                let (mut state, mut model, fixture) = setup();
                let cache = fixture.cache;
                let first = fixture.partial[0];
                let second = fixture.partial[1];
                let third = fixture.partial[2];

                // Allocate a second object from the node-head slab.  Two
                // objects remain allocated while the 62-object remainder is
                // detached, matching the refill's copied-prefix ownership.
                let allocated0 = object_address(first, 64, 0);
                let allocated1 = get_from_partial_node(&mut state, &mut model, cache)
                    .unwrap()
                    .expect("second partial object");
                assert_eq!(allocated1, object_address(first, 64, 1));

                // Force the real slow-free caller rather than returning the
                // object to a per-CPU sheaf.  Detach first, then snapshot the
                // full pair that the optimistic return will later compare.
                slabmem::set_pfmemalloc(&mut model, first).unwrap();
                state.node_lists[cache as usize]
                    .remove_partial(&mut model, first)
                    .unwrap();
                let (head, count) = slabmem::freelist_detach(&model, first).unwrap();
                assert_eq!((head, count), (2, 62));
                let old = slabmem::pair_snapshot_mut(&model, first).unwrap();
                let shared = SharedSlub::new(state, model);

                if free_allocated {
                    shared
                        .kmem_cache_free_on_cpu(1, cache, &ZONELIST, allocated0)
                        .unwrap();
                    // The production free has changed the pair and added the
                    // slab back to the partial tail before the stale CAS.
                    assert_eq!(shared.freelist_observation(cache, first).unwrap(), (0, 63));
                }

                let optimistic = shared
                    .return_refill_remainder_with_snapshot_shared(cache, first, head, count, old)
                    .unwrap();
                assert_eq!(optimistic, !free_allocated);

                let expected_inuse = if free_allocated { 1 } else { 2 };
                let expected_tail = if free_allocated { 0 } else { -1 };
                assert_eq!(
                    shared.freelist_observation(cache, first).unwrap(),
                    (2, expected_inuse)
                );
                let observation = shared.slab_observation_on_cpu(cache, first).unwrap();
                assert_eq!(observation.0, expected_inuse);
                assert!(observation.1);
                assert_eq!(observation.2, 3);
                assert_eq!(observation.3, second);

                // The complete remainder is still linked, including the
                // terminal link to the concurrently freed object (or NULL in
                // the neighboring no-conflict control).
                for object in 2..=63 {
                    let expected = if object == 63 {
                        expected_tail
                    } else {
                        object as i32 + 1
                    };
                    assert_eq!(
                        shared
                            .freepointer_observation(cache, first, object)
                            .unwrap(),
                        expected
                    );
                }
                if free_allocated {
                    assert_eq!(shared.freepointer_observation(cache, first, 0).unwrap(), -1);
                }

                let null = slabmem::PARTIAL_NULL;
                assert_eq!(
                    shared.slab_list_links_on_cpu(cache, second).unwrap(),
                    (third, null)
                );
                assert_eq!(
                    shared.slab_list_links_on_cpu(cache, third).unwrap(),
                    (first, second)
                );
                assert_eq!(
                    shared.slab_list_links_on_cpu(cache, first).unwrap(),
                    (null, third)
                );
                assert_eq!(
                    shared.node_lock_observation_on_cpu(cache).unwrap(),
                    (false, true, 0)
                );
            };

            run(true);
            run(false);
        })
        .unwrap()
        .join()
        .unwrap();
}
