// SPDX-License-Identifier: GPL-2.0-only
//! `kfree_nolock` / `defer_free` / `deferred_percpu_work_fn` /
//! `__kfree_rcu_sheaf` pins (mm/slub.c:6557, 6509, 6193, 6903):
//! the NOLOCK fast path pushes to the main sheaf; under
//! sheaf-lock contention the object defers and only
//! `run_deferred_work` frees it. M-B.37 (the irq row) adds the
//! `rcu_sheaves` queue (shared `irq_work`, llist drain order,
//! the `irqs_disabled()` fork, the delivery retention pin) and
//! the `__kfree_rcu_sheaf` bootstrap/decline legs.

use buddy::{
    zone_spans, BuddyObjModel, MemmapSpan, PageArena, SectionTable, MIGRATE_UNMOVABLE,
    NR_SECTION_ROOTS, ZONE_DMA,
};
use memblock::RegionList;
use slub::cache::KmemCache;
use slub::defer::{
    defer_free, defer_free_on_cpu, defer_rcu_sheaf, defer_rcu_sheaf_on_cpu, kfree_nolock,
    run_deferred_work, run_deferred_work_on_cpu, DeferredWork, DEFER_QUEUE_CAP,
};
use slub::free::__kfree_rcu_sheaf;
use slub::geometry::{KmemCacheOrderObjects, OO_SHIFT};
use slub::gfp;
use slub::rcu::RcuKind;
use slub::shared::SharedSlub;
use slub::sheaf::{new_slab, SlubState, GFP_KERNEL, NR_POSSIBLE_CPUS, SHEAF_NONE};
use slub::slab::{
    alloc_from_new_slab, object_address, object_index, SlabError, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT,
    SLAB_FREE_NOLOCK,
};
use slub::slabmem;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

type Model = BuddyObjModel<'static>;
const ZONE_BASE: u64 = 0x3000_0000_0000;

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
    // Keep frequently read roots and usage metadata separate from the
    // per-page writes. Each
    // sparse request owns a fresh, pinned, zeroed allocation. Rounding
    // up consumes at most align - 1 bytes of the extra space.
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
    c.flags = 0;
    c.allocflags = gfp::GFP_COMP;
    c.oo = oo(0, 64);
    c.min = oo(0, 64);
    c.sheaf_capacity = 4;
    c
}

fn seed(model: &mut Model, base: u64) {
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, base)
        .unwrap();
}

/// Cache `a` (sheaf_capacity 4) with a pool main sheaf, one
/// slab at `base_pfn`, and `count` objects taken from it.
/// Returns (cache_id, main, objects).
fn setup_with_objects(
    state: &mut SlubState,
    model: &mut Model,
    base_pfn: u64,
    count: u32,
) -> (u32, u64, Vec<u64>) {
    seed(model, base_pfn);
    let zonelist = [ZONE_DMA];
    let a = state.registry.insert(test_cache("defer-a")).unwrap();
    let main = state.sheaf_pool.alloc(a, 4).unwrap();
    state.cache_sheaves[a as usize].percpu[0].main = main;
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
    (a, main, out)
}

#[test]
fn kfree_nolock_fast_path_pushes_to_main() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, main, objs) = setup_with_objects(&mut state, &mut model, 900, 1);
    let zonelist = [ZONE_DMA];
    kfree_nolock(&mut state, &mut model, &zonelist, a, objs[0]).unwrap();
    assert_eq!(state.sheaf_pool.get(main).unwrap().size, 1);
    assert_eq!(state.sheaf_pool.get(main).unwrap().objects[0], objs[0]);
    assert_eq!(state.deferred[0].pending_len(), 0);
    assert!(!state.deferred[0].irq_work_queued());
}

#[test]
fn kfree_nolock_null_and_unknown_are_noops() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, _objs) = setup_with_objects(&mut state, &mut model, 901, 0);
    let zonelist = [ZONE_DMA];
    kfree_nolock(&mut state, &mut model, &zonelist, a, 0).unwrap();
    // Unknown slab (the large_kmalloc WARN_ONCE + return).
    kfree_nolock(&mut state, &mut model, &zonelist, a, 0xdead_beef).unwrap();
    assert_eq!(state.deferred[0].pending_len(), 0);
    assert!(!state.deferred[0].irq_work_queued());
}

#[test]
fn kfree_nolock_defers_under_lock_contention() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, main, objs) = setup_with_objects(&mut state, &mut model, 902, 2);
    let zonelist = [ZONE_DMA];
    // A competing holder: the trylock declines, so both frees
    // defer instead of touching the slab.
    state.sheaf_lock(a).unwrap();
    kfree_nolock(&mut state, &mut model, &zonelist, a, objs[0]).unwrap();
    kfree_nolock(&mut state, &mut model, &zonelist, a, objs[1]).unwrap();
    assert_eq!(state.deferred[0].pending_len(), 2);
    assert!(state.deferred[0].irq_work_queued());
    assert_eq!(state.sheaf_pool.get(main).unwrap().size, 0);
    let idx = 902;
    assert_eq!(slabmem::inuse(&model, idx).unwrap(), 2, "not yet freed");
    state.sheaf_unlock(a).unwrap();

    // IRQ exit: the deferred work frees both objects.
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &zonelist).unwrap(),
        (2, 0)
    );
    assert_eq!(state.deferred[0].pending_len(), 0);
    assert!(!state.deferred[0].irq_work_queued());
    // Both objects freed: the slab is empty and (min_partial 0)
    // discarded by __slab_free, so its table entry is gone.
    assert!(!slabmem::is_slab(&model, 902));
    // Draining an empty queue is a no-op (and the UNQUEUED work
    // never delivers: the gate, the pin's `M` handler).
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &zonelist).unwrap(),
        (0, 0)
    );
}

#[test]
fn partial_take_trylock_decline_preserves_state() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, _objs) = setup_with_objects(&mut state, &mut model, 914, 2);
    let saved = state.node_lists[a as usize].lock_irqsave().unwrap();
    let before_head = slabmem::freelist_head(&model, 914).unwrap();
    let before_inuse = slabmem::inuse(&model, 914).unwrap();

    assert_eq!(
        slub::sheaf::get_from_partial_node_with_flags(&mut state, &mut model, a, false).unwrap(),
        None
    );
    assert_eq!(slabmem::freelist_head(&model, 914).unwrap(), before_head);
    assert_eq!(slabmem::inuse(&model, 914).unwrap(), before_inuse);
    state.node_lists[a as usize]
        .unlock_irqrestore(saved)
        .unwrap();
}

#[test]
fn deferred_free_restores_node_list_lock_and_irq() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 915, 1);
    let zonelist = [ZONE_DMA];
    defer_free(&mut state, a, objs[0]).unwrap();
    let interrupts = state.cpus[0].interrupts_enabled();

    run_deferred_work(&mut state, &mut model, &zonelist).unwrap();
    assert!(!state.node_lists[a as usize].list_lock.held);
    assert_eq!(state.node_lists[a as usize].preempt_depth, 0);
    assert_eq!(state.cpus[0].interrupts_enabled(), interrupts);
}

#[test]
fn record_cmpxchg_conflict_returns_current_pair() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (_a, _main, _objs) = setup_with_objects(&mut state, &mut model, 916, 2);
    let expected = slabmem::pair_snapshot_mut(&model, 916).unwrap();
    let desired = slub::slabmem::FreelistSnapshot {
        freelist: 0,
        counters: expected.counters,
    };
    slabmem::set_freelist_head(&mut model, 916, 77).unwrap();

    let conflict = slabmem::compare_exchange_freelist(&model, 916, expected, desired)
        .unwrap()
        .unwrap_err();
    assert_eq!(conflict.freelist as i64 as i32, 77);
    assert_eq!(slabmem::freelist_head(&model, 916).unwrap(), 77);
}

#[test]
fn defer_free_queues_irq_work_only_on_first_add() {
    let mut state = SlubState::new();
    assert!(defer_free(&mut state, 0, object_address(910, 64, 0)).unwrap());
    assert!(!defer_free(&mut state, 0, object_address(910, 64, 1)).unwrap());
    assert_eq!(state.deferred[0].pending_len(), 2);
    assert!(state.deferred[0].irq_work_queued());
    // The preempt guard is balanced.
    assert_eq!(state.cpus[0].preempt_depth(), 0);
}

#[test]
fn defer_free_overflow_fails_loud() {
    let mut state = SlubState::new();
    for i in 0..DEFER_QUEUE_CAP as u64 {
        defer_free(&mut state, 0, object_address(920, 64, i as u32)).unwrap();
    }
    assert_eq!(
        defer_free(&mut state, 0, object_address(920, 64, 0)),
        Err(SlabError::DeferredQueueOverflow)
    );
}

#[test]
fn kfree_nolock_cache_mismatch_fails_loud() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 903, 1);
    let b = state.registry.insert(test_cache("defer-b")).unwrap();
    let zonelist = [ZONE_DMA];
    assert_eq!(
        kfree_nolock(&mut state, &mut model, &zonelist, b, objs[0]),
        Err(SlabError::ObjectCacheMismatch(objs[0], b, a))
    );
    assert_eq!(state.deferred[0].pending_len(), 0);
}

// ---------------------------------------------------------------------------
// M-B.37 (the irq row) — the rcu_sheaves queue, the shared irq_work,
// the `__kfree_rcu_sheaf` legs.
// ---------------------------------------------------------------------------

/// The `local_trylock` decline → `fail:` false (slub.c:6207-6208):
/// no queue grows, the model lock stays exactly as the holder left
/// it.
#[test]
fn kfree_rcu_sheaf_trylock_decline_fails() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 904, 1);
    let zonelist = [ZONE_DMA];
    state.sheaf_lock(a).unwrap();
    assert!(!__kfree_rcu_sheaf(
        &mut state,
        &mut model,
        &zonelist,
        a,
        objs[0],
        SLAB_FREE_NOLOCK
    )
    .unwrap());
    state.sheaf_unlock(a).unwrap();
    assert_eq!(state.deferred[0].sheaf_pending_len(), 0);
    assert_eq!(state.rcu.pending_len(), 0);
}

/// `!cache_has_sheaves(s)` (the bootstrap/debug cache): unlock +
/// fail (slub.c:6215-6218); the unlock is witnessed by the
/// blocking lock then succeeding.
#[test]
fn kfree_rcu_sheaf_declines_without_sheaves() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (_a, _main, objs) = setup_with_objects(&mut state, &mut model, 905, 1);
    let mut c = test_cache("defer-nosheaf");
    c.sheaf_capacity = 0;
    let b = state.registry.insert(c).unwrap();
    let zonelist = [ZONE_DMA];
    assert!(!__kfree_rcu_sheaf(
        &mut state,
        &mut model,
        &zonelist,
        b,
        objs[0],
        SLAB_FREE_NOLOCK
    )
    .unwrap());
    state.sheaf_lock(b).unwrap();
    state.sheaf_unlock(b).unwrap();
}

/// The bootstrap `pcs->spare && pcs->spare->size == 0` take-over
/// (slub.c:6221-6225) — the spare MOVES to rcu_free.
#[test]
fn kfree_rcu_sheaf_bootstrap_empty_spare_takeover() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 906, 1);
    let zonelist = [ZONE_DMA];
    let spare = state.sheaf_pool.alloc(a, 4).unwrap();
    state.cache_sheaves[a as usize].percpu[0].spare = spare;
    assert!(__kfree_rcu_sheaf(
        &mut state,
        &mut model,
        &zonelist,
        a,
        objs[0],
        SLAB_FREE_NOLOCK
    )
    .unwrap());
    let pcs = &state.cache_sheaves[a as usize].percpu[0];
    assert_eq!(pcs.rcu_free, spare);
    assert_eq!(pcs.spare, SHEAF_NONE);
    let sh = state.sheaf_pool.get(spare).unwrap();
    assert_eq!(sh.size, 1);
    assert_eq!(sh.objects[0], objs[0]);
    assert_eq!(state.deferred[0].sheaf_pending_len(), 0);
}

/// The bootstrap `barn_get_empty_sheaf(barn, allow_spin)` arm
/// (slub.c:6231-6233): the barn's empty sheaf is taken (the
/// `allow_spin=false` trylock path — the barn is uncontended
/// here).
#[test]
fn kfree_rcu_sheaf_bootstrap_barn_get() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 907, 1);
    let zonelist = [ZONE_DMA];
    let empty = state.sheaf_pool.alloc(a, 4).unwrap();
    state.barns[a as usize].put_empty_sheaf(empty).unwrap();
    assert_eq!(state.barns[a as usize].nr_empty(), 1);
    assert!(__kfree_rcu_sheaf(
        &mut state,
        &mut model,
        &zonelist,
        a,
        objs[0],
        SLAB_FREE_NOLOCK
    )
    .unwrap());
    assert_eq!(state.cache_sheaves[a as usize].percpu[0].rcu_free, empty);
    assert_eq!(state.barns[a as usize].nr_empty(), 0);
}

/// The capacity detach with IRQs ENABLED: the direct
/// `call_rcu(&rcu_sheaf->rcu_head, rcu_free_sheaf)` arm
/// (slub.c:6299-6301) — the rcu queue takes a SHEAF entry, the
/// dpw stays empty.
#[test]
fn kfree_rcu_sheaf_detach_direct_callrcu_arm() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 908, 4);
    let zonelist = [ZONE_DMA];
    let s1 = state.sheaf_pool.alloc(a, 4).unwrap();
    state.cache_sheaves[a as usize].percpu[0].rcu_free = s1;
    for o in &objs {
        assert!(
            __kfree_rcu_sheaf(&mut state, &mut model, &zonelist, a, *o, SLAB_FREE_NOLOCK).unwrap()
        );
    }
    assert_eq!(
        state.cache_sheaves[a as usize].percpu[0].rcu_free,
        SHEAF_NONE
    );
    let sh = state.sheaf_pool.get(s1).unwrap();
    assert_eq!(sh.size, 4);
    assert_eq!(sh.node, 0); // `numa_node_id()`
    assert_eq!(state.rcu.pending_len(), 1);
    assert!(
        matches!(state.rcu.pending_slice()[0],
                 Some((RcuKind::Sheaf(s, c), _)) if s == s1 && c == a),
        "the direct arm enqueues the SHEAF kind"
    );
    assert_eq!(state.deferred[0].sheaf_pending_len(), 0);
    assert!(!state.deferred[0].irq_work_queued());
}

/// The capacity detach with IRQs DISABLED (the
/// `!allow_spin && irqs_disabled()` fork): the full sheaf joins
/// `dpw->rcu_sheaves` (the rcu queue does NOT grow); only the
/// delivery enqueues it.
#[test]
fn kfree_rcu_sheaf_detach_irqs_defer_arm() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 909, 4);
    let zonelist = [ZONE_DMA];
    state.cpus[0].set_interrupts_enabled(false);
    let s1 = state.sheaf_pool.alloc(a, 4).unwrap();
    state.cache_sheaves[a as usize].percpu[0].rcu_free = s1;
    for o in &objs {
        assert!(
            __kfree_rcu_sheaf(&mut state, &mut model, &zonelist, a, *o, SLAB_FREE_NOLOCK).unwrap()
        );
    }
    assert_eq!(state.rcu.pending_len(), 0);
    assert_eq!(state.deferred[0].sheaf_pending_len(), 1);
    assert!(state.deferred[0].irq_work_queued());
    // The delivery drains the sheaf leg into the rcu FIFO.
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &zonelist).unwrap(),
        (0, 1)
    );
    assert_eq!(state.deferred[0].sheaf_pending_len(), 0);
    assert_eq!(state.rcu.pending_len(), 1);
    assert!(matches!(state.rcu.pending_slice()[0],
                 Some((RcuKind::Sheaf(s, c), _)) if s == s1 && c == a));
}

/// The `rcu_sheaves` drain is the llist HEAD order —
/// MOST-RECENT-FIRST (`llist_add` prepends): the newest sheaf
/// enqueues into the rcu FIFO FIRST.
#[test]
fn rcu_sheaves_drain_order_is_llist_newest_first() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let a = state.registry.insert(test_cache("defer-a")).unwrap();
    let zonelist = [ZONE_DMA];
    let s1 = state.sheaf_pool.alloc(a, 4).unwrap();
    let s2 = state.sheaf_pool.alloc(a, 4).unwrap();
    assert!(defer_rcu_sheaf(&mut state, a, s1).unwrap()); // queued on the first add
    assert!(!defer_rcu_sheaf(&mut state, a, s2).unwrap()); // second: not was-empty
    assert_eq!(state.deferred[0].sheaf_pending_len(), 2);
    assert!(state.deferred[0].irq_work_queued());
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &zonelist).unwrap(),
        (0, 2)
    );
    assert!(
        matches!(state.rcu.pending_slice()[0],
                 Some((RcuKind::Sheaf(s, _), _)) if s == s2),
        "s2 (newest) drains FIRST"
    );
    assert!(matches!(state.rcu.pending_slice()[1],
                 Some((RcuKind::Sheaf(s, _), _)) if s == s1));
}

/// The `objects` drain runs MOST-RECENT-FIRST (the llist head
/// order, slub.c:6524-6545): `__slab_free` pushes each object
/// onto the slab freelist singly, so the LAST drained (the
/// oldest deferral) ends up at the freelist HEAD. The corpus
/// witness is the rd-defer-drain L line's head index (probe P1
/// DETECTED a FIFO mutant, docs/design/irq-recheck.md §4); this
/// unit pins the FULL two-link chain (head + next), which the
/// single L-line head only half-sees.
#[test]
fn objects_drain_order_is_llist_newest_first() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    // 3 objects allocated, 2 deferred: the slab keeps one live
    // object (stays partial — no discard to confuse the read).
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 914, 3);
    let zonelist = [ZONE_DMA];
    state.sheaf_lock(a).unwrap();
    kfree_nolock(&mut state, &mut model, &zonelist, a, objs[0]).unwrap();
    kfree_nolock(&mut state, &mut model, &zonelist, a, objs[1]).unwrap();
    state.sheaf_unlock(a).unwrap();
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &zonelist).unwrap(),
        (2, 0)
    );
    // objs[1] deferred LAST is the llist head → drained FIRST;
    // objs[0] drains LAST → its push is the freelist head.
    let s = *state.registry.get(a).unwrap();
    let head = slabmem::freelist_head(&model, 914).unwrap();
    assert_eq!(
        head as u32,
        object_index(914, s.size, objs[0]).unwrap(),
        "the freelist head is the LAST-drained (oldest-deferred) object"
    );
    // And the second link is the FIRST-drained (newest-deferred)
    // one (the whole LIFO chain, newest deferral deepest).
    let next = slabmem::get_freepointer(&model, 914, s.size, s.offset, head as u32).unwrap();
    assert_eq!(next as u32, object_index(914, s.size, objs[1]).unwrap());
}

/// All queues share the ONE `irq_work`: the second queue's
/// was-empty add is TRUE but the flag was already set; a single
/// delivery drains BOTH queues (slub.c:6523-6552).
#[test]
fn rcu_sheaves_and_objects_share_the_irq_work() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 910, 1);
    let zonelist = [ZONE_DMA];
    defer_free(&mut state, a, objs[0]).unwrap();
    assert!(state.deferred[0].irq_work_queued());
    let s1 = state.sheaf_pool.alloc(a, 4).unwrap();
    assert!(defer_rcu_sheaf(&mut state, a, s1).unwrap());
    assert!(state.deferred[0].irq_work_queued());
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &zonelist).unwrap(),
        (1, 1)
    );
    assert!(!state.deferred[0].irq_work_queued());
    assert_eq!(state.rcu.pending_len(), 1);
}

/// The `rcu_sheaves` bound fails loud (the unbounded pin llist —
/// the model's bound), and the defer arm carries NO preempt
/// bracket (the leg runs under the local_trylock).
#[test]
fn sheaf_queue_overflow_fails_loud() {
    let mut state = SlubState::new();
    for i in 0..DEFER_QUEUE_CAP as u64 {
        defer_rcu_sheaf(&mut state, 0, i).unwrap();
    }
    assert_eq!(
        defer_rcu_sheaf(&mut state, 0, 999),
        Err(SlabError::SheafDeferQueueOverflow)
    );
    assert_eq!(state.cpus[0].preempt_depth(), 0);
}

/// The delivery's retention discipline (recorded model deviation —
/// the pin's `call_rcu` is infallible): on an rcu-FIFO overflow the
/// failed sheaf entry STAYS queued and the queued flag is RE-ARMED
/// so the survivor can be delivered again.
#[test]
fn sheaves_leg_retention_on_rcu_overflow() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, _objs) = setup_with_objects(&mut state, &mut model, 911, 0);
    let zonelist = [ZONE_DMA];
    let s1 = state.sheaf_pool.alloc(a, 4).unwrap();
    defer_rcu_sheaf(&mut state, a, s1).unwrap();
    for i in 0..slub::rcu::RCU_QUEUE_CAP as u64 {
        state.rcu.call_rcu(RcuKind::Slab(0x1000 + i, 0)).unwrap();
    }
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &zonelist),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(state.deferred[0].sheaf_pending_len(), 1);
    assert!(state.deferred[0].irq_work_queued());
}

/// Drain-then-RE-QUEUE: the queued flag clears at the delivery and
/// the next first add re-arms it (the `M J M` corpus leg).
#[test]
fn requeue_after_delivery() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 912, 2);
    let zonelist = [ZONE_DMA];
    state.sheaf_lock(a).unwrap();
    kfree_nolock(&mut state, &mut model, &zonelist, a, objs[0]).unwrap();
    state.sheaf_unlock(a).unwrap();
    assert!(state.deferred[0].irq_work_queued());
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &zonelist).unwrap(),
        (1, 0)
    );
    assert!(!state.deferred[0].irq_work_queued());
    state.sheaf_lock(a).unwrap();
    kfree_nolock(&mut state, &mut model, &zonelist, a, objs[1]).unwrap();
    state.sheaf_unlock(a).unwrap();
    assert!(state.deferred[0].irq_work_queued());
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &zonelist).unwrap(),
        (1, 0)
    );
}

/// `deferred_percpu_work` is a `DEFINE_PER_CPU` instance: the work
/// joins and drains on the CURRENT cpu's slot only (the C
/// harness's `deferred_percpu_work[h_cpu]` array).
#[test]
fn deferred_work_is_per_cpu() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 913, 1);
    let zonelist = [ZONE_DMA];
    state.current_cpu = 1;
    defer_free(&mut state, a, objs[0]).unwrap();
    assert_eq!(state.deferred[1].pending_len(), 1);
    assert_eq!(state.deferred[0].pending_len(), 0);
    assert!(!state.deferred[0].irq_work_queued());
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &zonelist).unwrap(),
        (1, 0)
    );
    assert_eq!(state.deferred[1].pending_len(), 0);
}

#[test]
fn rejected_full_sheaf_keeps_prior_entries_and_unlocks() {
    for irq_off in [false, true] {
        let mut model = seeded_model();
        let mut state = SlubState::new();
        let (a, _, objs) = setup_with_objects(&mut state, &mut model, 908, 4);
        let id = state.sheaf_pool.alloc(a, 4).unwrap();
        state.cache_sheaves[a as usize].percpu[0].rcu_free = id;
        state.cpus[0].set_interrupts_enabled(!irq_off);
        let cap = if irq_off {
            DEFER_QUEUE_CAP
        } else {
            slub::rcu::RCU_QUEUE_CAP
        };
        for _ in 0..cap {
            let fill = state.sheaf_pool.alloc(a, 4).unwrap();
            if irq_off {
                defer_rcu_sheaf(&mut state, a, fill).unwrap();
            } else {
                state.rcu.call_rcu(RcuKind::SheafNoBarn(fill, a)).unwrap();
            }
        }
        let push = |st: &mut SlubState, m: &mut Model, o| {
            __kfree_rcu_sheaf(st, m, &[ZONE_DMA], a, o, SLAB_FREE_NOLOCK)
        };
        for o in &objs[..3] {
            assert!(push(&mut state, &mut model, *o).unwrap());
        }
        assert_eq!(
            push(&mut state, &mut model, objs[3]),
            Err(if irq_off {
                SlabError::SheafDeferQueueOverflow
            } else {
                SlabError::RcuQueueOverflow
            })
        );
        assert_eq!(state.cache_sheaves[a as usize].percpu[0].rcu_free, id);
        assert_eq!(state.sheaf_pool.get(id).unwrap().size, 3);
        assert!(state.sheaf_trylock(a));
        state.sheaf_unlock(a).unwrap();
        if irq_off {
            assert_eq!(
                run_deferred_work(&mut state, &mut model, &[ZONE_DMA]),
                Err(SlabError::RcuQueueOverflow)
            );
        } else {
            slub::rcu::synchronize_rcu(&mut state, &mut model, &[ZONE_DMA]).unwrap();
        }
        assert!(push(&mut state, &mut model, objs[3]).unwrap());
        assert_eq!(&state.sheaf_pool.get(id).unwrap().objects[..4], &objs[..]);
    }
}

#[test]
fn rejected_object_retains_remaining_work_on_target_cpu() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _, objs) = setup_with_objects(&mut state, &mut model, 908, 3);
    state.current_cpu = 1;
    defer_free(&mut state, a, objs[0]).unwrap();
    defer_free(&mut state, a, ZONE_BASE + 900 * 4096).unwrap();
    defer_free(&mut state, a, objs[1]).unwrap();
    let id = state.sheaf_pool.alloc(a, 4).unwrap();
    defer_rcu_sheaf(&mut state, a, id).unwrap();
    state.current_cpu = 0;
    assert!(slub::flush::deferred_work_barrier(&mut state, &mut model, &[ZONE_DMA]).is_err());
    assert_eq!(state.current_cpu, 0);
    assert_eq!(state.deferred[1].pending_len(), 2);
    assert_eq!(state.deferred[1].sheaf_pending_len(), 1);
    assert!(state.deferred[1].irq_work_queued());
    assert_eq!(slabmem::inuse(&model, 908).unwrap(), 2);
}

#[test]
fn shared_object_queue_hands_off_every_entry() {
    let work = Arc::new(DeferredWork::new());
    let completed = Arc::new(AtomicUsize::new(0));
    let mut producers = Vec::new();
    for producer in 0..4u64 {
        let work = work.clone();
        let completed = completed.clone();
        producers.push(std::thread::spawn(move || {
            for i in 0..16u64 {
                work.llist_add(0, producer * 16 + i).unwrap();
            }
            completed.fetch_add(1, Ordering::SeqCst);
        }));
    }

    // Elect the sole delivery consumer after the first producer publishes
    // work.  All subsequent draining uses the production batch cursor.
    while !work.irq_work_queued() {
        std::thread::yield_now();
    }
    assert!(work.begin_delivery());

    let mut seen = HashSet::new();
    while completed.load(Ordering::SeqCst) < 4 || work.pending_len() != 0 {
        work.begin_object_batch();
        let mut n = 0;
        while let Some(entry) = work.take_object_for_delivery() {
            assert!(seen.insert(entry.1), "duplicate object handoff");
            n += 1;
            work.finish_object_delivery();
        }
        if n == 0 {
            std::thread::yield_now();
        }
    }
    for producer in producers {
        producer.join().unwrap();
    }

    assert_eq!(seen.len(), DEFER_QUEUE_CAP);
    for object in 0..DEFER_QUEUE_CAP as u64 {
        assert!(seen.contains(&object), "missing object {object}");
    }
    assert_eq!(work.pending_len(), 0);
    // Finish the active owner before electing any work reclaimed while the
    // batch was draining; a second election must not overlap the first.
    work.finish_delivery();
    if work.irq_work_queued() {
        assert!(work.begin_delivery());
        work.finish_delivery();
    }
    assert!(!work.irq_work_queued());
}

#[test]
fn shared_sheaf_processing_retains_owner_across_new_arrivals() {
    let work = Arc::new(DeferredWork::new());
    work.llist_add_sheaf(0, 7).unwrap();
    assert!(work.begin_delivery());
    let first = work.take_sheaf_for_delivery().unwrap();
    assert_eq!(first, (0, 7));
    assert_eq!(work.sheaf_pending_len(), 1);

    // A failed hand-off leaves the processing owner in place.  A newer
    // arrival cannot displace it or be lost.
    work.rearm_delivery();
    work.finish_delivery();
    assert!(work.llist_add_sheaf(0, 8).unwrap());
    assert!(work.begin_delivery());
    assert_eq!(work.take_sheaf_for_delivery().unwrap(), first);
    assert_eq!(work.sheaf_pending_len(), 2);
    work.finish_sheaf_delivery();
    assert!(work.take_sheaf_for_delivery().is_none());
    work.finish_delivery();
    assert!(work.begin_delivery());
    assert_eq!(work.take_sheaf_for_delivery().unwrap(), (0, 8));
    work.finish_sheaf_delivery();
    assert_eq!(work.sheaf_pending_len(), 0);
    assert!(work.take_sheaf_for_delivery().is_none());
    work.finish_delivery();
    assert!(!work.irq_work_queued());
}

#[test]
fn delivery_election_excludes_a_reclaim_until_finish() {
    let work = Arc::new(DeferredWork::new());
    work.llist_add(0, 1).unwrap();
    assert!(work.begin_delivery());

    // A failed delivery re-arms the same per-CPU work item.  The next
    // execution must wait for the active owner to finish, not elect a
    // second consumer over the first one's owned batch.
    work.rearm_delivery();
    assert!(!work.begin_delivery());

    work.finish_delivery();
    assert!(work.begin_delivery());
    work.finish_delivery();
    assert!(!work.irq_work_queued());
}

#[test]
fn delivery_owner_survives_irq_finish_until_release() {
    let work = Arc::new(DeferredWork::new());
    work.llist_add(0, 1).unwrap();
    assert!(work.begin_delivery());
    work.rearm_delivery();

    // BUSY may be cleared before IRQ restoration, as in irq_work_single,
    // but the active owner must still block a second election until the
    // restoration handoff has completed.
    work.finish_irq_work();
    assert!(!work.begin_delivery());
    work.release_delivery();
    assert!(work.begin_delivery());
    work.finish_delivery();
}

#[test]
fn shared_producers_and_delivery_preserve_ownership() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 914, 4);
    let shared = Arc::new(SharedSlub::new(state, model));
    let completed = Arc::new(AtomicUsize::new(0));
    let mut producers = Vec::new();
    for object in objs.iter().copied() {
        let shared = shared.clone();
        let completed = completed.clone();
        producers.push(std::thread::spawn(move || {
            shared.defer_free(a, object).unwrap();
            completed.fetch_add(1, Ordering::SeqCst);
        }));
    }

    let zonelist = [ZONE_DMA];
    let mut freed = 0;
    while completed.load(Ordering::SeqCst) < 4 || shared.pending_len() != 0 {
        let (object_count, _) = shared.run_deferred_work(&zonelist).unwrap();
        freed += object_count;
        if object_count == 0 {
            std::thread::yield_now();
        }
    }
    for producer in producers {
        producer.join().unwrap();
    }

    assert_eq!(freed, 4);
    assert_eq!(shared.pending_len(), 0);
    assert_eq!(shared.sheaf_pending_len(), 0);
}

#[test]
fn explicit_cpu_defer_preserves_context_and_overflow_cleanup() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 915, 2);
    state.current_cpu = 1;
    state.cpus[0].set_preempt_depth(3);

    assert!(defer_free_on_cpu(&state, 0, a, objs[0]).unwrap());
    assert!(!defer_free_on_cpu(&state, 0, a, objs[1]).unwrap());
    assert_eq!(state.current_cpu, 1);
    assert_eq!(state.cpus[0].preempt_depth(), 3);
    assert_eq!(state.cpus[1].preempt_depth(), 0);
    assert_eq!(state.deferred[0].pending_len(), 2);
    assert_eq!(state.deferred[1].pending_len(), 0);

    let id = state.sheaf_pool.alloc(a, 4).unwrap();
    assert!(defer_rcu_sheaf_on_cpu(&state, 0, a, id).unwrap());
    assert_eq!(state.deferred[0].sheaf_pending_len(), 1);
    assert_eq!(
        defer_free_on_cpu(&state, NR_POSSIBLE_CPUS, a, objs[0]),
        Err(SlabError::CpuOutOfRange(NR_POSSIBLE_CPUS))
    );
    assert_eq!(state.cpus[0].preempt_depth(), 3);

    for i in 0..(DEFER_QUEUE_CAP - 2) {
        defer_free_on_cpu(&state, 0, a, 0x1000 + i as u64).unwrap();
    }
    assert_eq!(
        defer_free_on_cpu(&state, 0, a, 0xdead),
        Err(SlabError::DeferredQueueOverflow)
    );
    assert_eq!(state.deferred[0].pending_len(), DEFER_QUEUE_CAP);
    assert_eq!(state.cpus[0].preempt_depth(), 3);
}

#[test]
fn explicit_cpu_defer_rejects_unrepresentable_outer_depth_without_queueing() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 917, 1);
    state.cpus[0].set_preempt_depth(u32::MAX);

    let result = defer_free_on_cpu(&state, 0, a, objs[0]);
    assert_eq!(result, Err(SlabError::PreemptDepthOverflow));
    assert_eq!(
        (
            result.is_err(),
            state.cpus[0].preempt_depth(),
            state.deferred[0].pending_len(),
        ),
        (true, u32::MAX, 0),
        "the bracket must fail before changing the outer depth or queue"
    );
}

#[test]
fn shared_explicit_cpu_queues_are_isolated() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 916, 2);
    state.current_cpu = 1;
    let id = state.sheaf_pool.alloc(a, 4).unwrap();
    let shared = Arc::new(SharedSlub::new(state, model));

    assert!(shared.defer_free_on_cpu(0, a, objs[0]).unwrap());
    assert!(!shared.defer_free_on_cpu(0, a, objs[1]).unwrap());
    assert!(shared.defer_rcu_sheaf_on_cpu(0, a, id).unwrap());
    assert_eq!(shared.pending_len_on_cpu(0).unwrap(), 2);
    assert_eq!(shared.sheaf_pending_len_on_cpu(0).unwrap(), 1);
    // The execution context remains CPU 1; neither queue was moved there.
    assert_eq!(shared.pending_len(), 0);
    assert_eq!(shared.sheaf_pending_len(), 0);
    assert_eq!(
        shared.pending_len_on_cpu(NR_POSSIBLE_CPUS),
        Err(SlabError::CpuOutOfRange(NR_POSSIBLE_CPUS))
    );
    assert_eq!(
        shared.sheaf_pending_len_on_cpu(NR_POSSIBLE_CPUS),
        Err(SlabError::CpuOutOfRange(NR_POSSIBLE_CPUS))
    );
}

#[test]
fn explicit_cpu_delivery_restores_context_and_retains_failure() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 917, 1);
    let zonelist = [ZONE_DMA];
    state.current_cpu = 1;
    defer_free_on_cpu(&state, 0, a, objs[0]).unwrap();
    let saved_irq = state.cpus[0].interrupts_enabled();

    assert_eq!(
        run_deferred_work_on_cpu(&mut state, &mut model, 0, &zonelist).unwrap(),
        (1, 0)
    );
    assert_eq!(state.current_cpu, 1);
    assert_eq!(state.cpus[0].interrupts_enabled(), saved_irq);
    assert_eq!(state.deferred[0].pending_len(), 0);

    defer_free_on_cpu(&state, 0, a, 0xdead_beef).unwrap();
    let saved_irq = state.cpus[0].interrupts_enabled();
    assert!(run_deferred_work_on_cpu(&mut state, &mut model, 0, &zonelist).is_err());
    assert_eq!(state.current_cpu, 1);
    assert_eq!(state.cpus[0].interrupts_enabled(), saved_irq);
    assert_eq!(state.deferred[0].pending_len(), 1);
    assert!(state.deferred[0].irq_work_queued());
    assert_eq!(
        run_deferred_work_on_cpu(&mut state, &mut model, NR_POSSIBLE_CPUS, &zonelist),
        Err(SlabError::CpuOutOfRange(NR_POSSIBLE_CPUS))
    );
    assert_eq!(state.current_cpu, 1);
}

#[test]
fn shared_explicit_cpu_delivery_restores_context() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 918, 2);
    state.current_cpu = 1;
    state.cpus[0].set_interrupts_enabled(true);
    state.cpus[1].set_interrupts_enabled(false);
    let shared = Arc::new(SharedSlub::new(state, model));
    shared.defer_free_on_cpu(0, a, objs[0]).unwrap();
    shared.defer_free(a, objs[1]).unwrap();

    assert_eq!(
        shared.run_deferred_work_on_cpu(0, &[ZONE_DMA]).unwrap(),
        (1, 0)
    );
    assert_eq!(shared.pending_len_on_cpu(0).unwrap(), 0);
    assert_eq!(shared.pending_len_on_cpu(1).unwrap(), 1);
    assert!(shared.interrupts_enabled_on_cpu(0).unwrap());
    assert!(!shared.interrupts_enabled_on_cpu(1).unwrap());
    assert_eq!(
        shared.interrupts_enabled_on_cpu(NR_POSSIBLE_CPUS),
        Err(SlabError::CpuOutOfRange(NR_POSSIBLE_CPUS))
    );
    // CPU 0 delivery leaves the CPU 1 entry and execution context intact.
    assert_eq!(shared.pending_len(), 1);
    assert_eq!(
        shared.run_deferred_work_on_cpu(NR_POSSIBLE_CPUS, &[ZONE_DMA]),
        Err(SlabError::CpuOutOfRange(NR_POSSIBLE_CPUS))
    );
}

#[test]
fn shared_explicit_rcu_producers_are_atomic() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, _objects) = setup_with_objects(&mut state, &mut model, 919, 0);
    let ids: Vec<u64> = (0..32)
        .map(|_| state.sheaf_pool.alloc(a, 4).unwrap())
        .collect();
    let shared = Arc::new(SharedSlub::new(state, model));
    let start = Arc::new(Barrier::new(NR_POSSIBLE_CPUS));
    let mut threads = Vec::new();
    for cpu in 0..NR_POSSIBLE_CPUS {
        let shared = shared.clone();
        let start = start.clone();
        let ids = ids[cpu * 8..(cpu + 1) * 8].to_vec();
        threads.push(std::thread::spawn(move || {
            start.wait();
            for id in ids {
                shared.defer_rcu_sheaf_on_cpu(cpu, a, id).unwrap();
            }
        }));
    }
    for thread in threads {
        thread.join().unwrap();
    }

    for cpu in 0..NR_POSSIBLE_CPUS {
        assert_eq!(shared.sheaf_pending_len_on_cpu(cpu).unwrap(), 8);
        assert!(shared.irq_work_queued_on_cpu(cpu).unwrap());
    }
}

#[test]
fn shared_explicit_object_producers_are_atomic() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _main, objs) = setup_with_objects(&mut state, &mut model, 920, 32);
    let shared = Arc::new(SharedSlub::new(state, model));
    let start = Arc::new(Barrier::new(NR_POSSIBLE_CPUS));
    let mut threads = Vec::new();
    for cpu in 0..NR_POSSIBLE_CPUS {
        let shared = shared.clone();
        let start = start.clone();
        let objects = objs[cpu * 8..(cpu + 1) * 8].to_vec();
        threads.push(std::thread::spawn(move || {
            start.wait();
            for object in objects {
                shared.defer_free_on_cpu(cpu, a, object).unwrap();
            }
        }));
    }
    for thread in threads {
        thread.join().unwrap();
    }

    for cpu in 0..NR_POSSIBLE_CPUS {
        assert_eq!(shared.pending_len_on_cpu(cpu).unwrap(), 8);
        assert!(shared.irq_work_queued_on_cpu(cpu).unwrap());
        assert_eq!(shared.preempt_depth_on_cpu(cpu).unwrap(), 0);
    }
}

#[test]
fn object_retry_preserves_wakeup_for_new_batch() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _, first) = setup_with_objects(&mut state, &mut model, 917, 1);
    let (b, _, next) = setup_with_objects(&mut state, &mut model, 918, 1);
    let irq = state.node_lists[a as usize].lock_irqsave().unwrap();
    defer_free_on_cpu(&state, 0, a, first[0]).unwrap();
    assert_eq!(
        run_deferred_work_on_cpu(&mut state, &mut model, 0, &[ZONE_DMA]),
        Err(SlabError::LocalLockContended)
    );
    state.node_lists[a as usize].unlock_irqrestore(irq).unwrap();
    assert!(defer_free_on_cpu(&state, 0, b, next[0]).unwrap());
    for remaining in [1, 0] {
        assert_eq!(
            run_deferred_work_on_cpu(&mut state, &mut model, 0, &[ZONE_DMA]),
            Ok((1, 0))
        );
        assert_eq!(state.deferred[0].pending_len(), remaining);
        assert_eq!(state.deferred[0].irq_work_queued(), remaining != 0);
        // min_partial is zero, so each last free discards its own slab.
        assert_eq!(
            slub::slabmem::inuse(&model, 917),
            Err(SlabError::SlabNotFound(917))
        );
        assert_eq!(
            slub::slabmem::inuse(&model, 918),
            if remaining == 1 {
                Ok(1)
            } else {
                Err(SlabError::SlabNotFound(918))
            }
        );
    }
}

#[test]
fn sheaf_detach_excludes_arrivals_until_next_delivery() {
    let work = DeferredWork::new();
    work.llist_add_sheaf(0, 1).unwrap();
    assert!(work.begin_delivery());
    // Arrival during the object leg still belongs to this sheaf batch.
    assert!(!work.llist_add_sheaf(0, 2).unwrap());
    assert_eq!(work.take_sheaf_for_delivery(), Some((0, 2)));
    assert!(work.llist_add_sheaf(0, 3).unwrap());
    assert_eq!(work.sheaf_pending_len(), 3);
    work.finish_sheaf_delivery();
    assert_eq!(work.take_sheaf_for_delivery(), Some((0, 1)));
    work.finish_sheaf_delivery();
    assert_eq!(work.take_sheaf_for_delivery(), None);
    work.finish_delivery();
    assert!(work.begin_delivery());
    assert_eq!(work.take_sheaf_for_delivery(), Some((0, 3)));
    work.finish_sheaf_delivery();
    work.finish_delivery();
    assert_eq!(work.sheaf_pending_len(), 0);
    assert!(!work.irq_work_queued());
}

fn setup_two_cpu_sheaves(state: &mut SlubState, model: &mut Model) -> (u32, u64, u64, Vec<u64>) {
    let (a, main0, objects) = setup_with_objects(state, model, 930, 4);
    let main1 = state.sheaf_pool.alloc(a, 4).unwrap();
    state.sheaf_pool.get_mut(main0).unwrap().objects[..2].copy_from_slice(&objects[..2]);
    state.sheaf_pool.get_mut(main0).unwrap().size = 2;
    state.sheaf_pool.get_mut(main1).unwrap().objects[..2].copy_from_slice(&objects[2..]);
    state.sheaf_pool.get_mut(main1).unwrap().size = 2;
    state.cache_sheaves[a as usize].percpu[1].main = main1;
    (a, main0, main1, objects)
}

#[test]
fn shared_fast_allocation_uses_independent_cpu_sheaves() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, main0, main1, objects) = setup_two_cpu_sheaves(&mut state, &mut model);
    let shared = Arc::new(SharedSlub::new(state, model));
    let start = Arc::new(Barrier::new(2));
    let mut threads = Vec::new();
    for cpu in 0..2usize {
        let shared = shared.clone();
        let start = start.clone();
        threads.push(std::thread::spawn(move || {
            start.wait();
            let mut allocated = Vec::new();
            for _ in 0..2 {
                allocated.push(
                    shared
                        .alloc_from_pcs_on_cpu(
                            cpu,
                            a,
                            &[ZONE_DMA],
                            GFP_KERNEL,
                            SLAB_ALLOC_DEFAULT,
                            NUMA_NO_NODE,
                        )
                        .unwrap()
                        .unwrap(),
                );
            }
            allocated
        }));
    }
    let cpu0 = threads.remove(0).join().unwrap();
    let cpu1 = threads.remove(0).join().unwrap();
    assert_eq!(cpu0, [objects[1], objects[0]]);
    assert_eq!(cpu1, [objects[3], objects[2]]);

    assert_eq!(shared.main_size_on_cpu(a, 0).unwrap(), 0);
    assert_eq!(shared.main_size_on_cpu(a, 1).unwrap(), 0);
    assert_eq!(
        shared.percpu_sheaves_on_cpu(a, 0).unwrap(),
        (main0, SHEAF_NONE)
    );
    assert_eq!(
        shared.percpu_sheaves_on_cpu(a, 1).unwrap(),
        (main1, SHEAF_NONE)
    );
}

#[test]
fn shared_fast_allocation_decline_preserves_owner_and_size() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _, _, objects) = setup_two_cpu_sheaves(&mut state, &mut model);
    assert!(state.sheaf_trylock_shared(a, 0, 99));
    let shared = Arc::new(SharedSlub::new(state, model));

    assert_eq!(
        shared
            .alloc_from_pcs_on_cpu(
                0,
                a,
                &[ZONE_DMA],
                GFP_KERNEL,
                SLAB_ALLOC_DEFAULT,
                NUMA_NO_NODE,
            )
            .unwrap(),
        None
    );
    assert_eq!(
        shared
            .alloc_from_pcs_on_cpu(
                1,
                a,
                &[ZONE_DMA],
                GFP_KERNEL,
                SLAB_ALLOC_DEFAULT,
                NUMA_NO_NODE,
            )
            .unwrap(),
        Some(objects[3])
    );

    assert_eq!(shared.main_size_on_cpu(a, 0).unwrap(), 2);
    assert_eq!(shared.main_size_on_cpu(a, 1).unwrap(), 1);
    assert_eq!(shared.sheaf_owner_on_cpu(a, 0).unwrap(), 99);
}

#[test]
fn shared_allocation_validates_inputs_before_mutation() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, _, _, _) = setup_two_cpu_sheaves(&mut state, &mut model);
    let shared = Arc::new(SharedSlub::new(state, model));

    assert_eq!(
        shared.alloc_from_pcs_on_cpu(
            NR_POSSIBLE_CPUS,
            a,
            &[ZONE_DMA],
            GFP_KERNEL,
            SLAB_ALLOC_DEFAULT,
            NUMA_NO_NODE,
        ),
        Err(SlabError::CpuOutOfRange(NR_POSSIBLE_CPUS))
    );
    assert_eq!(
        shared
            .alloc_from_pcs_on_cpu(0, u32::MAX, &[ZONE_DMA], GFP_KERNEL, SLAB_ALLOC_DEFAULT, 5,)
            .unwrap(),
        None
    );
    assert_eq!(
        shared.alloc_from_pcs_on_cpu(
            0,
            u32::MAX,
            &[ZONE_DMA],
            GFP_KERNEL,
            SLAB_ALLOC_DEFAULT,
            NUMA_NO_NODE,
        ),
        Err(SlabError::CacheIdOutOfRange(u32::MAX))
    );
    assert_eq!(shared.main_size_on_cpu(a, 0).unwrap(), 2);
}

#[test]
fn shared_empty_main_uses_existing_replacement() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, main0, main1, objects) = setup_two_cpu_sheaves(&mut state, &mut model);
    state.sheaf_pool.get_mut(main0).unwrap().size = 0;
    state.cache_sheaves[a as usize].percpu[0].spare = main1;
    let shared = Arc::new(SharedSlub::new(state, model));

    assert_eq!(
        shared
            .alloc_from_pcs_on_cpu(
                0,
                a,
                &[ZONE_DMA],
                GFP_KERNEL,
                SLAB_ALLOC_DEFAULT,
                NUMA_NO_NODE,
            )
            .unwrap(),
        Some(objects[3])
    );
    assert_eq!(shared.percpu_sheaves_on_cpu(a, 0).unwrap(), (main1, main0));
    assert_eq!(shared.main_size_on_cpu(a, 0).unwrap(), 1);
    assert_eq!(shared.main_size_on_cpu(a, 1).unwrap(), 1);
}

fn setup_slow_free_fixture(state: &mut SlubState, model: &mut Model) -> (u32, u64, u64, Vec<u64>) {
    let (a, main0, objects) = setup_with_objects(state, model, 940, 64);
    let main1 = state.sheaf_pool.alloc(a, 4).unwrap();
    state.sheaf_pool.get_mut(main0).unwrap().objects[0] = objects[0];
    state.sheaf_pool.get_mut(main0).unwrap().size = 1;
    state.sheaf_pool.get_mut(main1).unwrap().objects[0] = objects[1];
    state.sheaf_pool.get_mut(main1).unwrap().size = 1;
    state.cache_sheaves[a as usize].percpu[1].main = main1;
    slabmem::set_pfmemalloc(&mut *model, 940).unwrap();
    (a, main0, main1, objects)
}

#[test]
fn shared_slow_free_and_fast_allocation_preserve_ownership() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, main0, main1, objects) = setup_slow_free_fixture(&mut state, &mut model);
    let shared = Arc::new(SharedSlub::new(state, model));
    let start = Arc::new(Barrier::new(2));
    let free_shared = shared.clone();
    let free_start = start.clone();
    let free_object = objects[2];
    let free_thread = std::thread::spawn(move || {
        free_start.wait();
        free_shared
            .kmem_cache_free_on_cpu(0, a, &[ZONE_DMA], free_object)
            .unwrap();
    });
    let alloc_shared = shared.clone();
    let alloc_start = start.clone();
    let alloc_thread = std::thread::spawn(move || {
        alloc_start.wait();
        alloc_shared
            .alloc_from_pcs_on_cpu(
                1,
                a,
                &[ZONE_DMA],
                GFP_KERNEL,
                SLAB_ALLOC_DEFAULT,
                NUMA_NO_NODE,
            )
            .unwrap()
    });
    free_thread.join().unwrap();
    assert_eq!(alloc_thread.join().unwrap(), Some(objects[1]));

    assert_eq!(
        shared.slab_observation_on_cpu(a, 940).unwrap(),
        (63, true, 1, 940)
    );
    assert_eq!(shared.main_size_on_cpu(a, 0).unwrap(), 1);
    assert_eq!(shared.main_size_on_cpu(a, 1).unwrap(), 0);
    assert_eq!(shared.percpu_sheaves_on_cpu(a, 1).unwrap().0, main1);
    assert_eq!(shared.percpu_sheaves_on_cpu(a, 0).unwrap().0, main0);
}

#[test]
fn shared_free_fast_path_pushes_to_main() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (a, main, objects) = setup_with_objects(&mut state, &mut model, 941, 1);
    let shared = Arc::new(SharedSlub::new(state, model));
    shared
        .kmem_cache_free_on_cpu(0, a, &[ZONE_DMA], objects[0])
        .unwrap();
    assert_eq!(shared.main_size_on_cpu(a, 0).unwrap(), 1);
    assert_eq!(shared.percpu_sheaves_on_cpu(a, 0).unwrap().0, main);
    assert_eq!(shared.slab_observation_on_cpu(a, 941).unwrap().0, 1);
}

#[test]
fn deferred_cache_is_resolved_from_the_slab() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let (owner, _, objects) = setup_with_objects(&mut state, &mut model, 903, 2);
    let stale = state.registry.insert(test_cache("old")).unwrap();
    state.registry.get_mut(stale).unwrap().size = 0;
    defer_free(&mut state, stale, objects[1]).unwrap();
    assert_eq!(
        run_deferred_work(&mut state, &mut model, &[ZONE_DMA]),
        Ok((1, 0))
    );
    assert_eq!(slabmem::cache_id(&model, 903).unwrap(), owner);
    assert_eq!(slabmem::inuse(&model, 903).unwrap(), 1);
    assert_eq!(slabmem::freelist_head(&model, 903).unwrap(), 1);
}

#[test]
fn deferred_post_commit_error_does_not_retry_a_returned_object() {
    for shared in [false, true] {
        let mut model = seeded_model();
        let mut state = SlubState::new();
        let (a, _, objects) = setup_with_objects(&mut state, &mut model, 903, 1);
        state.registry.get_mut(a).unwrap().min_partial = 0;
        // Fault injection: list removal fails after the successful pair CAS.
        state.node_lists[a as usize]
            .remove_partial(&mut model, 903)
            .unwrap();
        slabmem::set_on_partial(&mut model, 903, true).unwrap();
        defer_free(&mut state, a, objects[0]).unwrap();
        let expected = Err(SlabError::SlabNotFound(903));
        if shared {
            let slub = SharedSlub::new(state, model);
            assert_eq!(slub.run_deferred_work(&[ZONE_DMA]), expected);
            assert_eq!(slub.pending_len(), 0);
            assert_eq!(slub.run_deferred_work(&[ZONE_DMA]), Ok((0, 0)));
        } else {
            assert_eq!(
                run_deferred_work(&mut state, &mut model, &[ZONE_DMA]),
                expected
            );
            assert_eq!(slabmem::inuse(&model, 903).unwrap(), 0);
            assert_eq!(state.deferred[0].pending_len(), 0);
            assert_eq!(
                run_deferred_work(&mut state, &mut model, &[ZONE_DMA]),
                Ok((0, 0))
            );
        }
    }
}

#[test]
fn explicit_cpu_delivery_routes_rcu_to_target_cpu() {
    let mut model = seeded_model();
    let mut state = SlubState::new();
    let mut rcu_cache = test_cache("defer-rcu");
    rcu_cache.flags = slub::cache::SLAB_TYPESAFE_BY_RCU;
    rcu_cache.min_partial = 0;
    let a = state.registry.insert(rcu_cache).unwrap();
    state.barns[a as usize].allocated = true;
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 945)
        .unwrap();
    let slab = new_slab(
        &mut state,
        &mut model,
        &[ZONE_DMA],
        a,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    let s = *state.registry.get(a).unwrap();
    let mut objects = [0u64; 1];
    alloc_from_new_slab(
        &mut model,
        &mut state.node_lists[a as usize],
        &s,
        slab.base_pfn,
        &mut objects,
        1,
    )
    .unwrap();
    let sheaf = state.sheaf_pool.alloc(a, 4).unwrap();
    assert_eq!(state.current_cpu, 0);

    defer_free_on_cpu(&state, 1, a, objects[0]).unwrap();
    defer_rcu_sheaf_on_cpu(&state, 1, a, sheaf).unwrap();
    assert_eq!(
        run_deferred_work_on_cpu(&mut state, &mut model, 1, &[ZONE_DMA]),
        Ok((1, 1))
    );
    assert_eq!(state.current_cpu, 0);
    assert_eq!(
        state.rcu_for_cpu_ref(0).unwrap().pending_len(),
        0,
        "CPU0 must not receive CPU1's deferred RCU callbacks"
    );
    assert_eq!(
        state.rcu_for_cpu_ref(1).unwrap().pending_len(),
        2,
        "both the RCU slab and sheaf belong to CPU1"
    );

    // Independent SharedSlub probe: fill CPU0's RCU queue to capacity while
    // CPU1's queue is empty. Running CPU1 delivery must use CPU1, not CPU0.
    let mut model2 = seeded_model();
    let mut state2 = SlubState::new();
    let (b, _, _) = setup_with_objects(&mut state2, &mut model2, 946, 0);
    for _ in 0..slub::rcu::RCU_QUEUE_CAP {
        let filler = state2.sheaf_pool.alloc(b, 4).unwrap();
        state2
            .rcu_for_cpu(0)
            .unwrap()
            .call_rcu(RcuKind::Sheaf(filler, b))
            .unwrap();
    }
    let cpu1_sheaf = state2.sheaf_pool.alloc(b, 4).unwrap();
    let shared = SharedSlub::new(state2, model2);
    shared.defer_rcu_sheaf_on_cpu(1, b, cpu1_sheaf).unwrap();
    assert_eq!(
        shared.run_deferred_work_on_cpu(1, &[ZONE_DMA]),
        Ok((0, 1)),
        "SharedSlub CPU1 delivery must enqueue onto CPU1's empty RCU queue"
    );
    assert_eq!(shared.sheaf_pending_len_on_cpu(1).unwrap(), 0);
}
