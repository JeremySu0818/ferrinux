// SPDX-License-Identifier: GPL-2.0-only
//! `pcs_flush_all` / `__pcs_flush_all_cpu` pins
//! (mm/slub.c:3048, 3075): spare/rcu_free detach under the
//! sheaf lock, main flush, RCU deferral of `rcu_free`, and
//! the dead-CPU flush without a lock.

use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use buddy::{
    zone_spans, BuddyObjModel, MemmapSpan, PageArena, SectionTable, MIGRATE_UNMOVABLE,
    NR_SECTION_ROOTS, PAGES_PER_SECTION, SECTION_MAP_SIZE, ZONE_DMA,
};
use memblock::RegionList;
use slub::cache::KmemCache;
use slub::flush::{
    __pcs_flush_all_cpu, cpuhp_offline, pcs_flush_all, register_slub_cpuhp, slub_cpu_dead,
    slub_cpu_setup,
};
use slub::geometry::{KmemCacheOrderObjects, OO_SHIFT};
use slub::gfp;
use slub::rcu::{synchronize_rcu, RcuKind};
use slub::sheaf::{new_slab, SlubState, SHEAF_NONE};
use slub::shrink::kmem_cache_shrink;
use slub::slab::{alloc_from_new_slab, SlabError, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};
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

fn test_cache(name: &'static str, capacity: u32) -> KmemCache {
    let mut c = KmemCache::new_zero();
    c.name = name;
    c.object_size = 64;
    c.size = 64;
    c.allocflags = gfp::GFP_COMP;
    c.oo = oo(0, 64);
    c.min = oo(0, 64);
    c.sheaf_capacity = capacity;
    c
}

/// Cache `a` with a slab at `base_pfn` and `count` objects
/// taken from it. Returns (cache_id, objects).
fn setup_slab(
    state: &mut SlubState,
    model: &mut Model,
    base_pfn: u64,
    count: u32,
) -> (u32, Vec<u64>) {
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, base_pfn)
        .unwrap();
    let zonelist = [ZONE_DMA];
    let a = state.registry.insert(test_cache("flush-a", 4)).unwrap();
    state.barns[a as usize].allocated = true;
    let slab = new_slab(
        state,
        model,
        &zonelist,
        a,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("seeded slab");
    assert_eq!(slab.base_pfn, base_pfn);
    let mut out = vec![0u64; count as usize];
    let s = *state.registry.get(a).unwrap();
    alloc_from_new_slab(
        &mut *model,
        &mut state.node_lists[a as usize],
        &s,
        base_pfn,
        &mut out,
        count,
    )
    .unwrap();
    (a, out)
}

/// Put `objs` into a fresh pool sheaf and return its id.
fn fill_sheaf(state: &mut SlubState, cache_id: u32, objs: &[u64]) -> u32 {
    let id = state.sheaf_pool.alloc(cache_id, 4).unwrap();
    let sheaf = state.sheaf_pool.get_mut(id).unwrap();
    sheaf.objects[..objs.len()].copy_from_slice(objs);
    sheaf.size = objs.len() as u32;
    id
}

#[test]
fn pcs_flush_all_detaches_and_flushes() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let (a, objs) = setup_slab(&mut state, &mut model, 950, 4);
    // main: 2 objects, spare: 1, rcu_free: 1.
    let main = fill_sheaf(&mut state, a, &objs[..2]);
    let spare = fill_sheaf(&mut state, a, &objs[2..3]);
    let rcu_free = fill_sheaf(&mut state, a, &objs[3..4]);
    state.cache_sheaves[a as usize].percpu[0].main = main;
    state.cache_sheaves[a as usize].percpu[0].spare = spare;
    state.cache_sheaves[a as usize].percpu[0].rcu_free = rcu_free;

    pcs_flush_all(&mut state, &mut model, &zonelist, a).unwrap();

    let pcs = &state.cache_sheaves[a as usize].percpu[0];
    assert_eq!(pcs.spare, SHEAF_NONE);
    assert_eq!(pcs.rcu_free, SHEAF_NONE);
    assert_eq!(pcs.main, main, "main id retained");
    assert_eq!(state.sheaf_pool.get(main).unwrap().size, 0);
    assert!(state.sheaf_pool.get(spare).is_err(), "spare memory freed");
    assert_eq!(state.rcu.pending_len(), 1, "rcu_free deferred");
    // 3 objects back on the slab; the rcu_free object is still
    // held by the deferred sheaf.
    let idx = 950;
    assert_eq!(slabmem::inuse(&model, idx).unwrap(), 1);

    // The grace period frees the rcu_free sheaf and its object.
    synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert_eq!(state.rcu.pending_len(), 0);
    assert!(state.sheaf_pool.get(rcu_free).is_err());
    assert!(!slabmem::is_slab(&model, 950), "slab discarded empty");
}

#[test]
fn pcs_flush_all_capacity_zero_is_noop() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let a = state.registry.insert(test_cache("flush-zero", 0)).unwrap();
    pcs_flush_all(&mut state, &mut model, &zonelist, a).unwrap();
    assert_eq!(state.rcu.pending_len(), 0);
}

#[test]
fn pcs_flush_all_cpu_dead_flush() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let (a, objs) = setup_slab(&mut state, &mut model, 951, 3);
    let main = fill_sheaf(&mut state, a, &objs[..1]);
    let spare = fill_sheaf(&mut state, a, &objs[1..2]);
    let rcu_free = fill_sheaf(&mut state, a, &objs[2..3]);
    state.cache_sheaves[a as usize].percpu[1].main = main;
    state.cache_sheaves[a as usize].percpu[1].spare = spare;
    state.cache_sheaves[a as usize].percpu[1].rcu_free = rcu_free;

    __pcs_flush_all_cpu(&mut state, &mut model, &zonelist, a, 1).unwrap();

    let pcs = &state.cache_sheaves[a as usize].percpu[1];
    assert_eq!(pcs.main, main, "main id retained, now empty");
    assert_eq!(state.sheaf_pool.get(main).unwrap().size, 0);
    assert_eq!(pcs.spare, SHEAF_NONE);
    assert_eq!(pcs.rcu_free, SHEAF_NONE);
    assert!(state.sheaf_pool.get(spare).is_err());
    assert_eq!(state.rcu.pending_len(), 1);
    // The BSP percpu state is untouched.
    assert_eq!(state.cache_sheaves[a as usize].percpu[0].main, SHEAF_NONE);

    assert_eq!(
        __pcs_flush_all_cpu(&mut state, &mut model, &zonelist, a, 4),
        Err(SlabError::CpuOutOfRange(4))
    );
}

/// The `slub_cpu_dead` cpuhp driver (slub.c:4255-4266): the
/// registry walk drains EVERY sheaf cache's dead-CPU sheaves, in
/// the `slab_caches` LIST order — `list_add` head-inserts
/// (slab_common.c:257) so the newest-created cache is visited
/// first; the `cache_has_sheaves` gate skips capacity-0 caches.
#[test]
fn slub_cpu_dead_drains_every_cache_newest_first() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    register_slub_cpuhp(&mut state).unwrap();
    let zonelist = [ZONE_DMA];
    // Cache a (created FIRST — upstream visits it LAST).
    let (a, objs_a) = setup_slab(&mut state, &mut model, 960, 3);
    let a_main = fill_sheaf(&mut state, a, &objs_a[..1]);
    let a_spare = fill_sheaf(&mut state, a, &objs_a[1..2]);
    let a_rcu = fill_sheaf(&mut state, a, &objs_a[2..3]);
    state.cache_sheaves[a as usize].percpu[1].main = a_main;
    state.cache_sheaves[a as usize].percpu[1].spare = a_spare;
    state.cache_sheaves[a as usize].percpu[1].rcu_free = a_rcu;
    // Cache b (created SECOND — upstream visits it FIRST).
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 961)
        .unwrap();
    let b = state.registry.insert(test_cache("flush-b", 4)).unwrap();
    state.barns[b as usize].allocated = true;
    let slab_b = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        b,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("seeded slab");
    assert_eq!(slab_b.base_pfn, 961);
    let mut objs_b = vec![0u64; 3];
    let sb = *state.registry.get(b).unwrap();
    alloc_from_new_slab(
        &mut model,
        &mut state.node_lists[b as usize],
        &sb,
        961,
        &mut objs_b,
        3,
    )
    .unwrap();
    let b_main = fill_sheaf(&mut state, b, &objs_b[..1]);
    let b_spare = fill_sheaf(&mut state, b, &objs_b[1..2]);
    let b_rcu = fill_sheaf(&mut state, b, &objs_b[2..3]);
    state.cache_sheaves[b as usize].percpu[1].main = b_main;
    state.cache_sheaves[b as usize].percpu[1].spare = b_spare;
    state.cache_sheaves[b as usize].percpu[1].rcu_free = b_rcu;
    // A no-sheaves cache (capacity 0 — the cache_has_sheaves gate).
    let c = state
        .registry
        .insert(test_cache("flush-nosheaf", 0))
        .unwrap();

    cpuhp_offline(&mut state, &mut model, &zonelist, 1).unwrap();
    assert!(!state.cpu_online[1]);

    // EVERY sheaf cache drained: main id retained but empty, spare
    // freed and cleared, rcu_free deferred and cleared.
    for (id, main, spare) in [(a, a_main, a_spare), (b, b_main, b_spare)] {
        let pcs = &state.cache_sheaves[id as usize].percpu[1];
        assert_eq!(pcs.main, main, "cache {id}: main id retained");
        assert_eq!(state.sheaf_pool.get(main).unwrap().size, 0);
        assert_eq!(pcs.spare, SHEAF_NONE);
        assert_eq!(pcs.rcu_free, SHEAF_NONE);
        assert!(state.sheaf_pool.get(spare).is_err(), "spare freed");
        // The main+spare objects returned to the slab; the rcu_free
        // object is still held by the deferred sheaf.
        let base = if id == a { 960 } else { 961 };
        let idx = base;
        assert_eq!(slabmem::inuse(&model, idx).unwrap(), 1);
    }
    // The gate cache is untouched (no sheaves existed).
    assert_eq!(state.cache_sheaves[c as usize].percpu[1].main, SHEAF_NONE);
    // The LIST ORDER pin: b's rcu_free handoff precedes a's in the
    // RCU queue (newest-created first, per list_add head-insert).
    let pending: Vec<RcuKind> = state
        .rcu
        .pending_slice()
        .iter()
        .flatten()
        .map(|(kind, _)| *kind)
        .collect();
    assert_eq!(
        pending,
        vec![
            RcuKind::SheafNoBarn(b_rcu, b),
            RcuKind::SheafNoBarn(a_rcu, a)
        ],
        "slab_caches visit order is newest-first"
    );
    // The BSP sheaves are untouched (the dead CPU was 1).
    assert_eq!(state.cache_sheaves[a as usize].percpu[0].main, SHEAF_NONE);
    assert_eq!(state.cache_sheaves[b as usize].percpu[0].main, SHEAF_NONE);
}

/// An unregistered CPUHP step is empty and is skipped by the core's
/// state walk (kernel/cpu.c:935-955).  The offline transition still
/// happens, but no SLUB callback is invented and populated sheaves stay
/// owned by their slots.
#[test]
fn cpuhp_offline_before_registration_skips_empty_step() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let (a, objs) = setup_slab(&mut state, &mut model, 962, 3);
    let main = fill_sheaf(&mut state, a, &objs[..1]);
    let spare = fill_sheaf(&mut state, a, &objs[1..2]);
    let rcu_free = fill_sheaf(&mut state, a, &objs[2..3]);
    state.cache_sheaves[a as usize].percpu[1].main = main;
    state.cache_sheaves[a as usize].percpu[1].spare = spare;
    state.cache_sheaves[a as usize].percpu[1].rcu_free = rcu_free;

    cpuhp_offline(&mut state, &mut model, &zonelist, 1).unwrap();

    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.cpu_state[1], slub::cpuhp::CPUHP_OFFLINE);
    let pcs = &state.cache_sheaves[a as usize].percpu[1];
    assert_eq!(pcs.main, main);
    assert_eq!(pcs.spare, spare);
    assert_eq!(pcs.rcu_free, rcu_free);
    assert_eq!(state.rcu.pending_len(), 0);
}

/// A model-only abort mid-walk must not lose or half-flush
/// anything: the CPU bounds check runs before ANY mutation at the
/// `__pcs_flush_all_cpu` entry, so the first attempted (newest)
/// cache aborts the whole walk with zero side effects.
#[test]
fn slub_cpu_dead_leaves_online_transition_to_core() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    register_slub_cpuhp(&mut state).unwrap();
    let zonelist = [ZONE_DMA];

    slub_cpu_dead(&mut state, &mut model, &zonelist, 1).unwrap();

    // The pinned callback only drains sheaves. The x86 CPU-down path
    // clears the online bit before the control-CPU callback runs.
    assert!(state.cpu_online[1]);
}

#[test]
fn slub_cpu_dead_out_of_range_cpu_flushes_nothing() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    register_slub_cpuhp(&mut state).unwrap();
    let zonelist = [ZONE_DMA];
    let (a, objs_a) = setup_slab(&mut state, &mut model, 963, 2);
    let a_main = fill_sheaf(&mut state, a, &objs_a[..1]);
    let a_spare = fill_sheaf(&mut state, a, &objs_a[1..2]);
    state.cache_sheaves[a as usize].percpu[1].main = a_main;
    state.cache_sheaves[a as usize].percpu[1].spare = a_spare;

    assert_eq!(
        cpuhp_offline(&mut state, &mut model, &zonelist, 4),
        Err(SlabError::CpuOutOfRange(4))
    );
    let pcs = &state.cache_sheaves[a as usize].percpu[1];
    assert_eq!(pcs.main, a_main);
    assert_eq!(state.sheaf_pool.get(a_main).unwrap().size, 1);
    assert_eq!(pcs.spare, a_spare);
    assert_eq!(state.rcu.pending_len(), 0);
}

/// `slub_cpu_setup` (slub.c:4206-4253): the `node_isset(nid,
/// slab_barn_nodes)` early return is the whole function in the
/// single-node configuration (`slab_barn_nodes = {0}`,
/// slub.c:8757-8761; `cpu_to_node` ≡ 0) — success, no state
/// touched, for every CPU.
#[test]
fn slub_cpu_setup_noop_single_node() {
    slub_cpu_setup(0).unwrap();
    slub_cpu_setup(1).unwrap();
    slub_cpu_setup(slub::sheaf::NR_POSSIBLE_CPUS - 1).unwrap();
}

/// Overflow through the real caller: `kmem_cache_shrink` →
/// `pcs_flush_all` with a full `RcuQueue`. Upstream `call_rcu` is
/// infallible (slub.c:3070); the bounded model queue must return
/// the `rcu_free` ownership to its slot on the failed handoff,
/// and a retry after a grace period must defer + free it exactly
/// once.
#[test]
fn shrink_flush_overflow_retains_and_retries() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let (a, objs) = setup_slab(&mut state, &mut model, 953, 4);
    let main = fill_sheaf(&mut state, a, &objs[..2]);
    let spare = fill_sheaf(&mut state, a, &objs[2..3]);
    let rcu_free = fill_sheaf(&mut state, a, &objs[3..4]);
    state.cache_sheaves[a as usize].percpu[0].main = main;
    state.cache_sheaves[a as usize].percpu[0].spare = spare;
    state.cache_sheaves[a as usize].percpu[0].rcu_free = rcu_free;
    // Fill the queue behind the flush's handoff target.
    let fill = state.registry.insert(test_cache("filler", 4)).unwrap();
    for _ in 0..slub::rcu::RCU_QUEUE_CAP {
        let sheaf = state.sheaf_pool.alloc(fill, 4).unwrap();
        state
            .rcu
            .call_rcu(RcuKind::SheafNoBarn(sheaf, fill))
            .unwrap();
    }

    rcu::gp::boot_smp_cpus_if_needed(0b0011);
    state.current_cpu = 1;
    // Overflow: the completed spare flush stands, but the
    // rejected `rcu_free` handoff returns to its slot.
    assert_eq!(
        kmem_cache_shrink(&mut state, &mut model, &zonelist, a),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(state.current_cpu, 1);
    let pcs = &state.cache_sheaves[a as usize].percpu[0];
    assert_eq!(pcs.spare, SHEAF_NONE, "the spare flush completed");
    assert!(state.sheaf_pool.get(spare).is_err());
    assert_eq!(
        pcs.rcu_free, rcu_free,
        "the rejected handoff returns ownership to the slot"
    );
    assert_eq!(pcs.main, main);
    assert_eq!(
        state.sheaf_pool.get(main).unwrap().size,
        2,
        "main untouched"
    );
    assert_eq!(state.sheaf_pool.get(rcu_free).unwrap().size, 1);
    assert_eq!(
        state.rcu_for_cpu_ref(0).unwrap().pending_len(),
        slub::rcu::RCU_QUEUE_CAP
    );
    let idx = 953;
    assert_eq!(
        slabmem::inuse(&model, idx).unwrap(),
        3,
        "only the spare flushed"
    );

    // Drain the CPU0 backlog in its owning context; the later handoff and
    // retry remain on that same queue.
    state.current_cpu = 0;
    // The grace period drains the backlog at the rcu_do_batch
    // quantum (M-B.33: one advance dispatches DEFAULT_RCU_BLIMIT=10
    // and carries the DONE remainder to the next).
    synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert_eq!(
        state.rcu_for_cpu_ref(0).unwrap().pending_len(),
        slub::rcu::RCU_QUEUE_CAP - slub::rcu::DEFAULT_RCU_BLIMIT,
        "one quantum dispatched, the DONE remainder retained"
    );
    while state.rcu_for_cpu_ref(0).unwrap().pending_len() != 0 {
        synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    }
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);
    assert_eq!(
        kmem_cache_shrink(&mut state, &mut model, &zonelist, a),
        Ok(1)
    );
    let pcs = &state.cache_sheaves[a as usize].percpu[0];
    assert_eq!(pcs.rcu_free, SHEAF_NONE);
    assert_eq!(
        state.rcu_for_cpu_ref(0).unwrap().pending_len(),
        1,
        "deferred exactly once"
    );
    assert!(state.sheaf_pool.get(rcu_free).is_ok());
    assert_eq!(state.sheaf_pool.get(main).unwrap().size, 0, "main flushed");

    // The next grace period frees the sheaf and its object once.
    synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);
    assert!(
        state.sheaf_pool.get(rcu_free).is_err(),
        "freed exactly once"
    );
    assert!(
        !slabmem::is_slab(&model, 953),
        "the last object flushed: slab discarded empty"
    );
}

/// Failed-spare-flush cleanup: the spare flush fails loud before
/// the `rcu_free` handoff (a non-slab object); both detached
/// sheaves must return to their pcs slots (upstream has no
/// failure branch to drop them into).
#[test]
fn pcs_flush_all_failed_spare_flush_restores_slots() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let (a, objs) = setup_slab(&mut state, &mut model, 954, 3);
    let main = fill_sheaf(&mut state, a, &objs[..1]);
    // The spare carries one address that is not in any slab:
    // virt_to_slab fails loud before any free is applied.
    let spare = fill_sheaf(&mut state, a, &[ZONE_BASE + 900 * 4096]);
    let rcu_free = fill_sheaf(&mut state, a, &objs[2..3]);
    state.cache_sheaves[a as usize].percpu[0].main = main;
    state.cache_sheaves[a as usize].percpu[0].spare = spare;
    state.cache_sheaves[a as usize].percpu[0].rcu_free = rcu_free;

    let err = pcs_flush_all(&mut state, &mut model, &zonelist, a);
    assert!(
        matches!(err, Err(SlabError::SlabNotFound(_))),
        "the spare flush fails loud: {err:?}"
    );
    let pcs = &state.cache_sheaves[a as usize].percpu[0];
    assert_eq!(pcs.spare, spare, "the failed spare returns to its slot");
    assert_eq!(pcs.rcu_free, rcu_free, "the un-enqueued sheaf is not lost");
    assert_eq!(pcs.main, main);
    assert_eq!(state.rcu.pending_len(), 0, "nothing was deferred");
    assert_eq!(state.sheaf_pool.get(spare).unwrap().size, 1);
    assert_eq!(state.sheaf_pool.get(rcu_free).unwrap().size, 1);
    assert_eq!(
        state.sheaf_pool.get(main).unwrap().size,
        1,
        "main untouched"
    );
    let idx = 954;
    assert_eq!(
        slabmem::inuse(&model, idx).unwrap(),
        3,
        "no partial effects"
    );
}

// ---------------------------------------------------------------------------
// M-B.38 — the flush_all_cpus_locked driver family (docs/design/
// flush-recheck.md): has_pcs_used, the online drain, the rcu-sheaf
// barrier, the mem-offline sweep.
// ---------------------------------------------------------------------------

/// cpu0's pcs with a 2-object main sheaf on cache `a` (the other
/// cpus stay bootstrapped-empty).
fn park_main(state: &mut SlubState, a: u32, cpu: usize, objs: &[u64]) {
    let main = fill_sheaf(state, a, objs);
    state.cache_sheaves[a as usize].percpu[cpu].main = main;
}

#[test]
fn has_pcs_used_reads_every_slot() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, objs) = setup_slab(&mut state, &mut model, 960, 4);
    let zero = state.registry.insert(test_cache("hu-zero", 0)).unwrap();
    // Capacity 0: never used (the mem-offline gate witness).
    assert!(!slub::flush::has_pcs_used(&state, zero, 0));
    // Bootstrapped pcs: main exists but EMPTY, no spare/rcu_free.
    let main = fill_sheaf(&mut state, a, &[]);
    state.cache_sheaves[a as usize].percpu[0].main = main;
    assert!(!slub::flush::has_pcs_used(&state, a, 0));
    assert!(!slub::flush::has_pcs_used(&state, a, 1), "out-of-slot cpu");
    // NON-EMPTY main → used.
    state.sheaf_pool.get_mut(main).unwrap().size = 1;
    assert!(slub::flush::has_pcs_used(&state, a, 0));
    state.sheaf_pool.get_mut(main).unwrap().size = 0;
    // spare → used.
    let spare = fill_sheaf(&mut state, a, &objs[1..2]);
    state.cache_sheaves[a as usize].percpu[0].spare = spare;
    assert!(slub::flush::has_pcs_used(&state, a, 0));
    state.cache_sheaves[a as usize].percpu[0].spare = SHEAF_NONE;
    // rcu_free → used.
    let rcu_free = fill_sheaf(&mut state, a, &objs[2..3]);
    state.cache_sheaves[a as usize].percpu[0].rcu_free = rcu_free;
    assert!(slub::flush::has_pcs_used(&state, a, 0));
}

#[test]
fn flush_all_cpus_locked_drains_online_skips_unused_and_dead() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let (a, objs) = setup_slab(&mut state, &mut model, 962, 4);
    park_main(&mut state, a, 0, &objs[..1]); // cpu0 used
    park_main(&mut state, a, 2, &objs[1..2]); // cpu2 used (ONLINE)
    park_main(&mut state, a, 3, &objs[2..3]); // cpu3 used but OFFLINE
    state.cpu_online[3] = false;
    // cpu1 stays bootstrapped-empty → gate skips it.

    slub::flush::flush_all_cpus_locked(&mut state, &mut model, &zonelist, a).unwrap();

    assert!(
        !state.slub_flush[0].skip && !state.slub_flush[2].skip,
        "used ONLINE cpus drained"
    );
    assert!(state.slub_flush[1].skip, "unused cpu skipped");
    assert_eq!(
        state.slub_flush[3].s,
        slub::init_chain::CACHE_NONE,
        "dead cpu never visited"
    );
    assert_eq!(state.current_cpu, 0, "the acting cpu is restored");
    assert_eq!(
        state
            .sheaf_pool
            .get(state.cache_sheaves[a as usize].percpu[0].main)
            .unwrap()
            .size,
        0
    );
    assert_eq!(
        state
            .sheaf_pool
            .get(state.cache_sheaves[a as usize].percpu[2].main)
            .unwrap()
            .size,
        0
    );
    assert_eq!(
        state
            .sheaf_pool
            .get(state.cache_sheaves[a as usize].percpu[3].main)
            .unwrap()
            .size,
        1,
        "the DEAD cpu's sheaf survives (its teardown owned the drain)"
    );
}

#[test]
fn flush_batch_pauses_workers_and_dead_cpu_drains_separately() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let (a, objs) = setup_slab(&mut state, &mut model, 968, 4);
    let main0 = fill_sheaf(&mut state, a, &objs[..1]);
    let main2 = fill_sheaf(&mut state, a, &objs[1..2]);
    let main3 = fill_sheaf(&mut state, a, &objs[2..3]);
    state.cache_sheaves[a as usize].percpu[0].main = main0;
    state.cache_sheaves[a as usize].percpu[2].main = main2;
    state.cache_sheaves[a as usize].percpu[3].main = main3;
    state.cpu_online[3] = false;
    register_slub_cpuhp(&mut state).unwrap();

    // SAFETY: the batch is flushed before these borrows end. No worker
    // is driven outside this batch while it is paused.
    let batch =
        unsafe { slub::flush::queue_flush_all_cpus_locked(&mut state, &mut model, &zonelist, a) }
            .unwrap();

    assert!(batch.queued(0));
    assert!(!batch.queued(1), "the unused CPU is skipped");
    assert!(batch.queued(2));
    assert!(!batch.queued(3), "the dead CPU is not in the online loop");
    assert!(batch.state().slub_flush[0].slot.work.work_pending());
    assert!(batch.state().slub_flush[2].slot.work.work_pending());
    assert_eq!(batch.state().current_cpu, 0, "queueing does not switch CPU");
    assert_eq!(batch.state().sheaf_pool.get(main0).unwrap().size, 1);
    assert_eq!(batch.state().sheaf_pool.get(main2).unwrap().size, 1);
    assert_eq!(batch.state().sheaf_pool.get(main3).unwrap().size, 1);
    assert_eq!(slabmem::inuse(batch.model(), 968).unwrap(), 4);

    batch.flush().unwrap();

    assert_eq!(state.current_cpu, 0, "the worker context is restored");
    assert_eq!(state.sheaf_pool.get(main0).unwrap().size, 0);
    assert_eq!(state.sheaf_pool.get(main2).unwrap().size, 0);
    assert_eq!(state.sheaf_pool.get(main3).unwrap().size, 1);
    assert_eq!(slabmem::inuse(&model, 968).unwrap(), 2);
    assert!(!state.slub_flush[0].slot.work.work_pending());
    assert!(!state.slub_flush[2].slot.work.work_pending());

    // CPUHP_SLUB_DEAD owns the removed CPU's separate drain. It must
    // not be replayed by the online flush batch.
    cpuhp_offline(&mut state, &mut model, &zonelist, 3).unwrap();
    assert_eq!(state.sheaf_pool.get(main3).unwrap().size, 0);
    assert_eq!(slabmem::inuse(&model, 968).unwrap(), 1);
}

#[test]
fn flush_batch_error_cancels_later_workers_and_retries() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let (a, objs) = setup_slab(&mut state, &mut model, 970, 4);
    let main0 = fill_sheaf(&mut state, a, &objs[..1]);
    let bad_spare = fill_sheaf(&mut state, a, &[ZONE_BASE + 900 * 4096]);
    let rcu0 = fill_sheaf(&mut state, a, &objs[1..2]);
    let main2 = fill_sheaf(&mut state, a, &objs[2..3]);
    state.cache_sheaves[a as usize].percpu[0].main = main0;
    state.cache_sheaves[a as usize].percpu[0].spare = bad_spare;
    state.cache_sheaves[a as usize].percpu[0].rcu_free = rcu0;
    state.cache_sheaves[a as usize].percpu[2].main = main2;

    // SAFETY: the batch is consumed by `flush`, including its error
    // cleanup, before the borrowed objects are released.
    let batch =
        unsafe { slub::flush::queue_flush_all_cpus_locked(&mut state, &mut model, &zonelist, a) }
            .unwrap();
    assert!(batch.queued(0) && batch.queued(2));
    assert!(
        matches!(batch.flush(), Err(SlabError::SlabNotFound(_))),
        "the invalid spare fails in the CPU0 worker"
    );

    assert!(!state.slub_flush[0].slot.work.work_pending());
    assert!(!state.slub_flush[2].slot.work.work_pending());
    assert_eq!(state.sheaf_pool.get(main2).unwrap().size, 1);
    let pcs = &state.cache_sheaves[a as usize].percpu[0];
    assert_eq!(pcs.spare, bad_spare);
    assert_eq!(pcs.rcu_free, rcu0);
    assert_eq!(state.sheaf_pool.get(main0).unwrap().size, 1);

    // Repair the fixture's invalid detached slots, then retry through
    // the production caller. Both online CPUs must drain exactly once.
    state.cache_sheaves[a as usize].percpu[0].spare = SHEAF_NONE;
    state.cache_sheaves[a as usize].percpu[0].rcu_free = SHEAF_NONE;
    slub::flush::flush_all_cpus_locked(&mut state, &mut model, &zonelist, a).unwrap();
    assert_eq!(state.sheaf_pool.get(main0).unwrap().size, 0);
    assert_eq!(state.sheaf_pool.get(main2).unwrap().size, 0);
    assert!(!state.slub_flush[0].slot.work.work_pending());
    assert!(!state.slub_flush[2].slot.work.work_pending());
}

#[test]
fn flush_rcu_sheaves_on_cache_is_unconditional_and_keeps_skip() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, objs) = setup_slab(&mut state, &mut model, 964, 2);
    // cpu1 owns an rcu_free sheaf; cpu0 owns nothing.
    let rcu_free = fill_sheaf(&mut state, a, &objs[..1]);
    state.cache_sheaves[a as usize].percpu[1].rcu_free = rcu_free;
    // A stale skip decision must SURVIVE (the pin's INIT_WORK
    // writes only the work and sfw->s — P3's contrast to the
    // flush_all_cpus_locked gate).
    state.slub_flush[1].skip = true;

    slub::flush::flush_rcu_sheaves_on_cache(&mut state, a).unwrap();

    assert_eq!(
        state.cache_sheaves[a as usize].percpu[1].rcu_free,
        SHEAF_NONE
    );
    assert!(state.slub_flush[1].skip, "the drain leg never touches skip");
    for cpu in 0..slub::sheaf::NR_POSSIBLE_CPUS {
        if state.cpu_online[cpu] {
            assert_eq!(state.slub_flush[cpu].s, a, "EVERY online cpu was targeted");
        }
    }
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);
    assert_eq!(
        state.rcu_for_cpu_ref(1).unwrap().pending_len(),
        1,
        "the detached sheaf reached call_rcu on its owning CPU"
    );
    assert!(
        matches!(state.rcu_for_cpu_ref(1).unwrap().pending_slice()[0], Some((RcuKind::SheafNoBarn(s, c), _)) if s == rcu_free && c == a)
    );
}

#[test]
fn flush_all_rcu_sheaves_barriers_first_and_dispatches_all() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let (a, objs) = setup_slab(&mut state, &mut model, 966, 2);
    // The dpw leg: a full rcu_free sheaf QUEUED by the gated path.
    let queued = fill_sheaf(&mut state, a, &objs[..1]);
    state.deferred[0].llist_add_sheaf(a, queued).unwrap();
    // The pcs leg: a second sheaf sitting in cpu1's rcu_free slot.
    let slotted = fill_sheaf(&mut state, a, &objs[1..2]);
    state.cache_sheaves[a as usize].percpu[1].rcu_free = slotted;
    rcu::gp::boot_smp_cpus_if_needed(0b0011);

    slub::flush::flush_all_rcu_sheaves(&mut state, &mut model, &zonelist).unwrap();

    assert_eq!(
        state.deferred[0].sheaf_pending_len(),
        0,
        "the barrier delivered FIRST"
    );
    let pending = (0..slub::sheaf::NR_POSSIBLE_CPUS)
        .map(|cpu| state.rcu_for_cpu_ref(cpu).unwrap().pending_len())
        .sum::<usize>();
    assert_eq!(
        pending, 0,
        "rcu_barrier dispatched every preceding callback"
    );
    let invoked = (0..slub::sheaf::NR_POSSIBLE_CPUS)
        .map(|cpu| state.rcu_for_cpu_ref(cpu).unwrap().n_cbs_invoked)
        .sum::<u64>();
    assert_eq!(invoked, 2, "both sheaf handoffs counted (tree.c:2685)");
    // The dpw handoff rode the BARN kind: a non-empty sheaf with
    // barn room is RETAINED on the full list (pin reuse). The
    // flush_rcu_sheaf handoff rode the NOBARN kind: flush + free.
    assert_eq!(
        state.barns[a as usize].nr_full(),
        1,
        "the barn kept the full sheaf"
    );
    assert!(
        state.sheaf_pool.get(slotted).is_err(),
        "the nobarn sheaf was freed"
    );
}

#[test]
fn deferred_work_barrier_runs_possible_cpus() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let (a, objs) = setup_slab(&mut state, &mut model, 968, 1);
    // Pending work on a DEAD cpu (the pin's for_each_possible_cpu):
    state.cpu_online[2] = false;
    let sh = fill_sheaf(&mut state, a, &objs[..1]);
    state.deferred[2].llist_add_sheaf(a, sh).unwrap();

    slub::flush::deferred_work_barrier(&mut state, &mut model, &zonelist).unwrap();

    assert_eq!(
        state.deferred[2].sheaf_pending_len(),
        0,
        "dead cpu's work ran too"
    );
    assert!(!state.deferred[2].irq_work_queued());
    assert_eq!(state.current_cpu, 0, "acting cpu restored");
}

#[test]
fn slab_mem_going_offline_sweeps_every_cache_and_returns_zero() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    // Two caches: `a` (sheaves, cpu0 sheaf parked) + `b` (capacity
    // 0, one fully-held slab).
    let (a, mut objs) = setup_slab(&mut state, &mut model, 970, 4);
    let b_slab = {
        model
            .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 972)
            .unwrap();
        let b = state
            .registry
            .insert(test_cache("flush-b-nosheaf", 0))
            .unwrap();
        state.barns[b as usize].allocated = true;
        let slab = new_slab(
            &mut state,
            &mut model,
            &zonelist,
            b,
            0,
            SLAB_ALLOC_DEFAULT,
            NUMA_NO_NODE,
        )
        .unwrap()
        .expect("seeded slab");
        let s = *state.registry.get(b).unwrap();
        let mut out = vec![0u64; 2];
        slub::slab::alloc_from_new_slab(
            &mut model,
            &mut state.node_lists[b as usize],
            &s,
            slab.base_pfn,
            &mut out,
            2,
        )
        .unwrap();
        slab.base_pfn
    };
    park_main(&mut state, a, 0, &objs.drain(..2).collect::<Vec<_>>());
    // Free the two remaining `a` objects directly to the slab
    // (cpu0 sheaf lock HELD would route around — here straight).
    let held = objs.clone();
    for o in held {
        slub::free::kmem_cache_free(&mut state, &mut model, &zonelist, a, o).unwrap();
    }

    let ret =
        slub::flush::slab_mem_going_offline_callback(&mut state, &mut model, &zonelist).unwrap();

    assert_eq!(ret, 0, "the callback's constant 0");
    // Cache a: sheaf drained into the slab → all four objects free
    // → the slab DISCARDED by the sweep's do-shrink/drain legs.
    assert!(!slabmem::is_slab(&model, 970), "the fully free a-slab died");
    // Cache b: capacity 0 — the sweep STILL did its node shrink; the
    // two held objects keep the slab alive.
    assert!(
        slabmem::is_slab(&model, b_slab),
        "held objects survive the sweep"
    );
}

#[test]
fn cpuhp_registration_errors_are_atomic() {
    let mut state = SlubState::new();
    register_slub_cpuhp(&mut state).unwrap();

    assert_eq!(
        register_slub_cpuhp(&mut state),
        Err(SlabError::CpuhpBusy(slub::cpuhp::CPUHP_SLUB_DEAD))
    );
    assert_eq!(
        state.cpuhp.setup_state_nocalls(0, Some("bad"), None, None),
        Err(SlabError::CpuhpInvalidState(0))
    );
    assert_eq!(
        state
            .cpuhp
            .setup_state_nocalls(slub::cpuhp::CPUHP_ONLINE, Some("bad"), None, None),
        Err(SlabError::CpuhpInvalidState(slub::cpuhp::CPUHP_ONLINE))
    );
    assert_eq!(
        state
            .cpuhp
            .setup_state_nocalls(slub::cpuhp::CPUHP_SLUB_DEAD + 1, None, None, None,),
        Err(SlabError::CpuhpInvalidName)
    );
    assert_eq!(
        state.cpuhp.setup_state_nocalls(
            slub::cpuhp::CPUHP_BP_PREPARE_DYN,
            Some("dynamic"),
            None,
            None,
        ),
        Err(SlabError::CpuhpDynamicStateUnsupported(
            slub::cpuhp::CPUHP_BP_PREPARE_DYN
        ))
    );

    // A failed registration did not replace or remove the live SLUB step.
    assert!(state.cpuhp.is_registered(slub::cpuhp::CPUHP_SLUB_DEAD));
    assert!(!state.cpuhp.is_registered(slub::cpuhp::CPUHP_SLUB_DEAD + 1));
}

static OBSERVED_ONLINE: AtomicUsize = AtomicUsize::new(usize::MAX);
static OBSERVED_HOTPLUG_STATE: AtomicUsize = AtomicUsize::new(usize::MAX);
static TEARDOWN_CALLS: AtomicUsize = AtomicUsize::new(0);
static ROLLBACK_CALLS: AtomicUsize = AtomicUsize::new(0);
static FAILED_STARTUP_CALLS: AtomicUsize = AtomicUsize::new(0);
static PANIC_ONCE_TEARDOWN: AtomicUsize = AtomicUsize::new(0);
static CPUHP_UNWIND_LOCK: Mutex<()> = Mutex::new(());

fn panic_once_teardown(
    _state: &mut SlubState,
    _model: &mut BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    if PANIC_ONCE_TEARDOWN.swap(0, Ordering::SeqCst) != 0 {
        panic!("cpuhp offline unwind");
    }
    Ok(())
}

#[test]
fn cpuhp_offline_unwind_releases_transition_and_allows_retry() {
    let _guard = CPUHP_UNWIND_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    PANIC_ONCE_TEARDOWN.store(1, Ordering::SeqCst);
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    state
        .cpuhp
        .setup_state_nocalls(
            slub::cpuhp::CPUHP_SLUB_DEAD,
            Some("panic-once"),
            None,
            Some(panic_once_teardown),
        )
        .unwrap();

    let first = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cpuhp_offline(&mut state, &mut model, &zonelist, 1)
    }));
    assert!(first.is_err(), "the teardown must unwind");

    // Repair the interrupted fixture before retrying, as a caller would after
    // diagnosing the panic.  The transition guard itself must not stay set.
    state.cpuhp.cpu_state[1] = slub::cpuhp::CPUHP_ONLINE;
    state.cpuhp.target[1] = slub::cpuhp::CPUHP_ONLINE;
    state.cpuhp.bringup[1] = true;
    state.cpuhp.rollback[1] = false;
    state.cpuhp.last_error[1] = None;
    state.cpuhp.rollback_error[1] = None;
    state.cpu_online[1] = true;

    let retry = cpuhp_offline(&mut state, &mut model, &zonelist, 1);
    assert!(retry.is_ok(), "transition retry failed: {retry:?}");
    assert!(!state.cpuhp.transition_active());
    assert_eq!(state.cpuhp.cpu_state[1], slub::cpuhp::CPUHP_OFFLINE);
    assert!(!state.cpu_online[1]);
}

#[test]
fn cpuhp_up_unwind_releases_transition_and_allows_retry() {
    let _guard = CPUHP_UNWIND_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    PANIC_ONCE_TEARDOWN.store(1, Ordering::SeqCst);
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    state.cpuhp.cpu_state[1] = slub::cpuhp::CPUHP_OFFLINE;
    state.cpuhp.target[1] = slub::cpuhp::CPUHP_OFFLINE;
    state.cpu_online[1] = false;
    state
        .cpuhp
        .setup_state_nocalls(6, Some("panic-once-up"), Some(panic_once_teardown), None)
        .unwrap();

    let first = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        slub::cpuhp::cpuhp_up_callbacks(
            &mut state,
            &mut model,
            &zonelist,
            1,
            slub::cpuhp::CPUHP_BRINGUP_CPU,
        )
    }));
    assert!(first.is_err(), "the startup callback must unwind");

    state.cpuhp.cpu_state[1] = slub::cpuhp::CPUHP_OFFLINE;
    state.cpuhp.target[1] = slub::cpuhp::CPUHP_OFFLINE;
    state.cpuhp.bringup[1] = true;
    state.cpuhp.rollback[1] = false;
    state.cpuhp.last_error[1] = None;
    state.cpuhp.rollback_error[1] = None;
    state.cpu_online[1] = false;

    let retry = slub::cpuhp::cpuhp_up_callbacks(
        &mut state,
        &mut model,
        &zonelist,
        1,
        slub::cpuhp::CPUHP_BRINGUP_CPU,
    );
    assert!(retry.is_ok(), "startup retry failed: {retry:?}");
    assert!(!state.cpuhp.transition_active());
    assert_eq!(state.cpuhp.cpu_state[1], slub::cpuhp::CPUHP_BRINGUP_CPU);
}

fn fail_once_teardown(
    state: &mut SlubState,
    _model: &mut BuddyObjModel<'_>,
    _zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    OBSERVED_ONLINE.store(state.cpu_online[cpu] as usize, Ordering::SeqCst);
    OBSERVED_HOTPLUG_STATE.store(state.cpuhp.cpu_state[cpu] as usize, Ordering::SeqCst);
    if TEARDOWN_CALLS.fetch_add(1, Ordering::SeqCst) == 0 {
        Err(SlabError::RcuQueueOverflow)
    } else {
        Ok(())
    }
}

fn rollback_observer(
    _state: &mut SlubState,
    _model: &mut BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    ROLLBACK_CALLS.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

fn failed_state_startup(
    _state: &mut SlubState,
    _model: &mut BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    FAILED_STARTUP_CALLS.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

#[test]
fn cpuhp_failure_restores_state_and_retries_without_rerunning_failed_startup() {
    OBSERVED_ONLINE.store(usize::MAX, Ordering::SeqCst);
    OBSERVED_HOTPLUG_STATE.store(usize::MAX, Ordering::SeqCst);
    TEARDOWN_CALLS.store(0, Ordering::SeqCst);
    ROLLBACK_CALLS.store(0, Ordering::SeqCst);
    FAILED_STARTUP_CALLS.store(0, Ordering::SeqCst);
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    state
        .cpuhp
        .setup_state_nocalls(
            slub::cpuhp::CPUHP_SLUB_DEAD,
            Some("fail-once"),
            Some(failed_state_startup),
            Some(fail_once_teardown),
        )
        .unwrap();
    state
        .cpuhp
        .setup_state_nocalls(
            slub::cpuhp::CPUHP_SLUB_DEAD + 1,
            Some("rollback-observer"),
            Some(rollback_observer),
            None,
        )
        .unwrap();

    assert_eq!(
        cpuhp_offline(&mut state, &mut model, &zonelist, 1),
        Err(SlabError::RcuQueueOverflow)
    );
    // The callback observes the core's already-cleared online bit and the
    // state decremented ahead of invocation (cpuhp_next_state).
    assert_eq!(OBSERVED_ONLINE.load(Ordering::SeqCst), 0);
    assert_eq!(
        OBSERVED_HOTPLUG_STATE.load(Ordering::SeqCst),
        (slub::cpuhp::CPUHP_SLUB_DEAD - 1) as usize
    );
    assert_eq!(TEARDOWN_CALLS.load(Ordering::SeqCst), 1);
    // Rollback starts above the failed state; its own startup is not rerun.
    assert_eq!(ROLLBACK_CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(FAILED_STARTUP_CALLS.load(Ordering::SeqCst), 0);
    assert_eq!(state.cpuhp.cpu_state[1], slub::cpuhp::CPUHP_ONLINE);
    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.last_error[1], Some(SlabError::RcuQueueOverflow));
    assert_eq!(state.cpuhp.rollback_error[1], None);

    // The transient failure can be retried through the same registered
    // callback; success completes the offline transition.
    cpuhp_offline(&mut state, &mut model, &zonelist, 1).unwrap();
    assert_eq!(TEARDOWN_CALLS.load(Ordering::SeqCst), 2);
    assert_eq!(ROLLBACK_CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(state.cpuhp.cpu_state[1], slub::cpuhp::CPUHP_OFFLINE);
    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.last_error[1], None);
}

static ALWAYS_ROLLBACK_CALLS: AtomicUsize = AtomicUsize::new(0);

fn always_failing_teardown(
    _state: &mut SlubState,
    _model: &mut BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    Err(SlabError::DeferredQueueOverflow)
}

fn always_failing_startup(
    _state: &mut SlubState,
    _model: &mut BuddyObjModel<'_>,
    _zonelist: &[usize],
    _cpu: usize,
) -> Result<(), SlabError> {
    ALWAYS_ROLLBACK_CALLS.fetch_add(1, Ordering::SeqCst);
    Err(SlabError::SheafDeferQueueOverflow)
}

#[test]
fn cpuhp_rollback_failure_keeps_both_errors_observable() {
    ALWAYS_ROLLBACK_CALLS.store(0, Ordering::SeqCst);
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    state
        .cpuhp
        .setup_state_nocalls(
            slub::cpuhp::CPUHP_SLUB_DEAD,
            Some("always-fails"),
            Some(always_failing_startup),
            Some(always_failing_teardown),
        )
        .unwrap();
    state
        .cpuhp
        .setup_state_nocalls(
            slub::cpuhp::CPUHP_SLUB_DEAD + 1,
            Some("rollback-fails"),
            Some(always_failing_startup),
            None,
        )
        .unwrap();

    assert_eq!(
        cpuhp_offline(&mut state, &mut model, &zonelist, 1),
        Err(SlabError::DeferredQueueOverflow)
    );
    assert_eq!(ALWAYS_ROLLBACK_CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(
        state.cpuhp.last_error[1],
        Some(SlabError::DeferredQueueOverflow)
    );
    assert_eq!(
        state.cpuhp.rollback_error[1],
        Some(SlabError::SheafDeferQueueOverflow)
    );
    assert_eq!(state.cpuhp.cpu_state[1], slub::cpuhp::CPUHP_SLUB_DEAD + 1);
    assert!(!state.cpu_online[1]);
}

static REENTRANT_RESULTS: AtomicUsize = AtomicUsize::new(0);

fn reentrant_callback(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    let mut seen = 0;
    if matches!(
        cpuhp_offline(state, model, zonelist, cpu),
        Err(SlabError::CpuhpTransitionActive)
    ) {
        seen |= 1;
    }
    if matches!(
        state.cpuhp.setup_state_nocalls(
            slub::cpuhp::CPUHP_SLUB_DEAD + 1,
            Some("nested-registration"),
            None,
            None,
        ),
        Err(SlabError::CpuhpRegistrationDuringTransition)
    ) {
        seen |= 2;
    }
    REENTRANT_RESULTS.store(seen, Ordering::SeqCst);
    Err(SlabError::RcuQueueOverflow)
}

#[test]
fn cpuhp_reentry_is_rejected_without_corrupting_transition() {
    REENTRANT_RESULTS.store(0, Ordering::SeqCst);
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    state
        .cpuhp
        .setup_state_nocalls(
            slub::cpuhp::CPUHP_SLUB_DEAD,
            Some("reentrant"),
            None,
            Some(reentrant_callback),
        )
        .unwrap();

    assert_eq!(
        cpuhp_offline(&mut state, &mut model, &zonelist, 1),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(REENTRANT_RESULTS.load(Ordering::SeqCst), 3);
    assert!(!state.cpuhp.transition_active());
    assert!(!state.cpuhp.is_registered(slub::cpuhp::CPUHP_SLUB_DEAD + 1));
    assert_eq!(state.cpuhp.cpu_state[1], slub::cpuhp::CPUHP_ONLINE);
    assert!(!state.cpu_online[1]);
    assert_eq!(state.cpuhp.last_error[1], Some(SlabError::RcuQueueOverflow));
}

#[test]
fn cpu_migration_rejects_locked_cpu_and_scoped_switch_restores() {
    let mut state = SlubState::new();
    let cache = state.registry.insert(test_cache("migrate", 4)).unwrap();
    state.sheaf_lock(cache).unwrap();

    assert_eq!(state.migrate_to(1), Err(SlabError::CpuMigrationBlocked(0)));
    assert_eq!(state.current_cpu, 0);
    assert!(state.sheaf_locks[cache as usize][0].held);
    state.sheaf_unlock(cache).unwrap();

    let value = state
        .with_cpu(1, |state| {
            assert_eq!(state.current_cpu, 1);
            Ok(7)
        })
        .unwrap();
    assert_eq!(value, 7);
    assert_eq!(state.current_cpu, 0);

    let error = state
        .with_cpu(1, |_| -> Result<(), SlabError> {
            Err(SlabError::RcuQueueOverflow)
        })
        .unwrap_err();
    assert_eq!(error, SlabError::RcuQueueOverflow);
    assert_eq!(state.current_cpu, 0);
}

#[test]
fn cpu_migration_dual_failure_retains_callback_error() {
    let mut state = SlubState::new();
    let cache = state
        .registry
        .insert(test_cache("migrate-dual", 4))
        .unwrap();

    let result = state.with_cpu(1, |state| -> Result<(), SlabError> {
        state.sheaf_lock(cache).unwrap();
        Err(SlabError::RcuQueueOverflow)
    });
    assert_eq!(result, Err(SlabError::CpuMigrationBlocked(1)));
    assert_eq!(state.restore_error(), Some(SlabError::RcuQueueOverflow));
    assert_eq!(state.current_cpu, 1);

    // Clean up the intentionally abandoned lock before reusing the state.
    state.sheaf_unlock(cache).unwrap();
    state.migrate_to(0).unwrap();
}

#[test]
fn flush_respects_shared_owner_and_retries() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (cache, objs) = setup_slab(&mut state, &mut model, 950, 2);
    let main = fill_sheaf(&mut state, cache, &objs[..1]);
    state.cache_sheaves[cache as usize].percpu[0].main = main;
    assert!(state.sheaf_trylock_shared(cache, 0, 1));
    assert_eq!(
        slub::flush::flush_all_cpus_locked(&mut state, &mut model, &[ZONE_DMA], cache),
        Err(SlabError::LocalLockContended)
    );
    assert_eq!(state.sheaf_pool.get(main).unwrap().size, 1);
    assert_eq!(slabmem::inuse(&model, 950).unwrap(), 2);
    state.sheaf_unlock_shared(cache, 0, 1).unwrap();
    slub::flush::flush_all_cpus_locked(&mut state, &mut model, &[ZONE_DMA], cache).unwrap();
    assert_eq!(state.sheaf_pool.get(main).unwrap().size, 0);
    assert_eq!(slabmem::inuse(&model, 950).unwrap(), 1);
}

#[test]
fn cpuhp_tears_down_starting_state() {
    use slub::cpuhp::CPUHP_SLUB_DEAD;
    let mut state = SlubState::new();
    let mut model = seeded_model();
    state
        .cpuhp
        .setup_state_nocalls(
            CPUHP_SLUB_DEAD,
            Some("start"),
            None,
            Some(always_failing_teardown),
        )
        .unwrap();
    state.cpuhp.cpu_state[1] = CPUHP_SLUB_DEAD;
    assert_eq!(
        cpuhp_offline(&mut state, &mut model, &[ZONE_DMA], 1),
        Err(SlabError::DeferredQueueOverflow)
    );
    assert_eq!(state.cpuhp.cpu_state[1], CPUHP_SLUB_DEAD);
    assert_eq!(state.cpuhp.target[1], CPUHP_SLUB_DEAD);
    assert!(state.cpuhp.rollback[1]);
}
