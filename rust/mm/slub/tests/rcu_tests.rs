// SPDX-License-Identifier: GPL-2.0-only
//! RCU deferred reclamation pins: deferred sheaves/slabs stay
//! present until `synchronize_rcu` runs a grace period, then
//! the upstream callbacks fire in FIFO order.

mod rcu_fixture;
use buddy::{MIGRATE_UNMOVABLE, ZONE_DMA};
use rcu_fixture::*;
use slub::cache::SLAB_TYPESAFE_BY_RCU;
use slub::geometry::KmemCacheOrderObjects;
use slub::rcu::{flush_rcu_free, free_slab_deferred, synchronize_rcu, RcuKind};
use slub::sheaf::{new_slab, SlabFreeState, SlubState, SHEAF_NONE};
use slub::slab::{SlabError, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};
use slub::slabmem;

#[test]
fn rcu_slab_deferred_until_grace_period() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let id = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let alloc = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    assert_eq!(alloc.base_pfn, 800);
    assert_eq!(state.vmstat.unreclaimable_b, 4096);

    // Deferred: the slab stays in the table, vmstat unchanged.
    free_slab_deferred(&mut state, &mut model, id, 800).unwrap();
    assert_eq!(state.rcu.pending_len(), 1);
    assert!(slabmem::is_slab(&model, 800));
    assert_eq!(state.vmstat.unreclaimable_b, 4096);

    // Grace period: the callback frees it.
    synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert_eq!(state.rcu.pending_len(), 0);
    assert_eq!(state.rcu.completed_gp, 1);
    assert!(!slabmem::is_slab(&model, 800));
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}

#[test]
fn rcu_burst_dispatches_blimit_quanta() {
    // M-B.33 (design slub-rcuqueue-machine.md P1): rcu_do_batch
    // (tree.c:2613-2615) dispatches at most max(blimit=10, len>>7)
    // DONE callbacks per pass; the quantum excess stays queued for
    // the next advance. A single dispatch freeing all 11 is the
    // retired full-drain model.
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 4, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let id = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let mut pfns = Vec::new();
    for _ in 0..11 {
        let alloc = new_slab(
            &mut state,
            &mut model,
            &zonelist,
            id,
            0,
            SLAB_ALLOC_DEFAULT,
            NUMA_NO_NODE,
        )
        .unwrap()
        .expect("slab");
        pfns.push(alloc.base_pfn);
    }
    for pfn in &pfns {
        free_slab_deferred(&mut state, &mut model, id, *pfn).unwrap();
    }
    assert_eq!(state.rcu.pending_len(), 11);
    assert_eq!(state.vmstat.unreclaimable_b, 11 * 4096);

    // One advance dispatches the blimit quantum; the DONE
    // remainder stays charged and queued (DONE is not released).
    // The RETURN is the rcu_do_batch invoked-count leg (tree.c:2684).
    let dispatched = synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert_eq!(
        dispatched,
        slub::rcu::DEFAULT_RCU_BLIMIT,
        "the advance returns its dispatched count"
    );
    assert_eq!(
        state.rcu.pending_len(),
        11 - slub::rcu::DEFAULT_RCU_BLIMIT,
        "quantum 10 dispatched, the FIFO tail carried"
    );
    assert_eq!(
        state.rcu.pending_slice()[0].map(|(kind, _)| kind),
        Some(RcuKind::Slab(pfns[10], id)),
        "the carried entry is the FIFO tail, still stamped"
    );
    assert_eq!(state.vmstat.unreclaimable_b, 4096, "still charged");

    // The next advance frees it (its stamp completed with the
    // first one: the carried batch needs no new grace period).
    let dispatched = synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert_eq!(dispatched, 1, "the carried FIFO tail dispatches");
    assert_eq!(state.rcu.pending_len(), 0);
    for pfn in &pfns {
        assert!(!slabmem::is_slab(&model, *pfn), "slab {pfn} freed");
    }
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}

#[test]
fn rcu_defer_stamps_the_awaited_grace_period() {
    // M-B.33 (P5): the entry stamp is the generation the callback
    // WAITS FOR (__call_rcu_common's rcu_seq_snap: a deferral while
    // no GP is open kicks completed+1), not the completed
    // generation at enqueue time.
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 1, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let id = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let first = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    free_slab_deferred(&mut state, &mut model, id, first.base_pfn).unwrap();
    assert_eq!(
        state.rcu.pending_slice()[0],
        Some((RcuKind::Slab(first.base_pfn, id), 1)),
        "stamp = the GP it waits for (0 completed + 1, the kick)"
    );
    synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert_eq!(state.rcu.completed_gp, 1);
    let second = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    free_slab_deferred(&mut state, &mut model, id, second.base_pfn).unwrap();
    assert_eq!(
        state.rcu.pending_slice()[0],
        Some((RcuKind::Slab(second.base_pfn, id), 2)),
        "the next kick waits completed + 1"
    );
    synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert_eq!(state.rcu.completed_gp, 2);
    assert_eq!(state.rcu.pending_len(), 0);
}

#[test]
fn rcu_slab_non_typesafe_frees_immediately() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 801)
        .unwrap();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let id = state.registry.insert(test_cache(0)).unwrap();
    new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap();
    free_slab_deferred(&mut state, &mut model, id, 801).unwrap();
    assert_eq!(state.rcu.pending_len(), 0);
    assert!(!slabmem::is_slab(&model, 801));
}

#[test]
fn rcu_sheaf_flush_rcu_free_deferred() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    seed_blocks(&mut model, 802, 1);
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let id = state.registry.insert(test_cache(0)).unwrap();
    state.registry.get_mut(id).unwrap().min_partial = 5;
    state.barns[id as usize].allocated = true;
    // A sheaf holding one real object (taken from a slab).
    let slab = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    let mut out = [0u64; 1];
    slub::slab::alloc_from_new_slab(
        &mut model,
        &mut state.node_lists[id as usize],
        &test_cache(0),
        slab.base_pfn,
        &mut out,
        1,
    )
    .unwrap();
    let sheaf = state.sheaf_pool.alloc(id, 4).unwrap();
    state.sheaf_pool.get_mut(sheaf).unwrap().objects[0] = out[0];
    state.sheaf_pool.get_mut(sheaf).unwrap().size = 1;
    state.cache_sheaves[id as usize].percpu[0].rcu_free = sheaf;

    assert!(flush_rcu_free(&mut state, id).unwrap());
    assert_eq!(
        state.cache_sheaves[id as usize].percpu[0].rcu_free,
        SHEAF_NONE
    );
    // Deferred: the sheaf is still in the pool, object not flushed.
    assert_eq!(state.sheaf_pool.get(sheaf).unwrap().size, 1);
    assert_eq!(state.rcu.pending_len(), 1);

    // Grace period: flushed + freed (barn full put is bypassed by
    // the nobarn form: the sheaf slot is released).
    synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert!(state.sheaf_pool.get(sheaf).is_err(), "sheaf freed after GP");
    assert_eq!(slabmem::inuse(&model, slab.base_pfn).unwrap(), 0);
}

#[test]
fn rcu_queue_overflow_fails_loud() {
    let mut state = SlubState::new();
    for _ in 0..slub::rcu::RCU_QUEUE_CAP {
        state.rcu.call_rcu(RcuKind::Slab(0, 0)).unwrap();
    }
    assert_eq!(
        state.rcu.call_rcu(RcuKind::Slab(0, 0)),
        Err(slub::slab::SlabError::RcuQueueOverflow)
    );
}

/// Fill the queue to `RCU_QUEUE_CAP` with real empty sheaves of
/// `fill_id` (a grace period releases every one of them).
fn fill_rcu_queue(state: &mut SlubState, fill_id: u32) {
    for _ in 0..slub::rcu::RCU_QUEUE_CAP {
        let sheaf = state.sheaf_pool.alloc(fill_id, 4).unwrap();
        state
            .rcu
            .call_rcu(RcuKind::SheafNoBarn(sheaf, fill_id))
            .unwrap();
    }
    assert_eq!(state.rcu.pending_len(), slub::rcu::RCU_QUEUE_CAP);
}

/// A cache with one slab, one object in a sheaf parked in
/// `percpu[0].rcu_free`. Returns (cache id, sheaf id, base pfn).
fn slot_sheaf_with_object(
    state: &mut SlubState,
    model: &mut Model,
    zonelist: &[usize],
    base_pfn: u64,
    min_partial: u32,
) -> (u32, u32, u64) {
    seed_blocks(model, base_pfn, 1);
    let id = state.registry.insert(test_cache(0)).unwrap();
    state.registry.get_mut(id).unwrap().min_partial = min_partial;
    let slab = new_slab(
        state,
        model,
        zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    let mut out = [0u64; 1];
    let s = *state.registry.get(id).unwrap();
    slub::slab::alloc_from_new_slab(
        &mut *model,
        &mut state.node_lists[id as usize],
        &s,
        slab.base_pfn,
        &mut out,
        1,
    )
    .unwrap();
    let sheaf = state.sheaf_pool.alloc(id, 4).unwrap();
    state.sheaf_pool.get_mut(sheaf).unwrap().objects[0] = out[0];
    state.sheaf_pool.get_mut(sheaf).unwrap().size = 1;
    state.cache_sheaves[id as usize].percpu[0].rcu_free = sheaf;
    (id, sheaf, slab.base_pfn)
}

/// Overflow handoff retention (slub.c:3069-3070 `call_rcu` —
/// upstream infallible; the bounded model queue must return
/// ownership, not clear the `pcs->rcu_free` slot).
#[test]
fn flush_rcu_free_overflow_retains_slot() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let fill = state.registry.insert(test_cache(0)).unwrap();
    fill_rcu_queue(&mut state, fill);
    let (id, sheaf, _) = slot_sheaf_with_object(&mut state, &mut model, &zonelist, 803, 5);

    assert_eq!(
        flush_rcu_free(&mut state, id),
        Err(slub::slab::SlabError::RcuQueueOverflow)
    );
    assert_eq!(
        state.cache_sheaves[id as usize].percpu[0].rcu_free, sheaf,
        "the rejected handoff returns ownership to the slot"
    );
    assert_eq!(state.rcu.pending_len(), slub::rcu::RCU_QUEUE_CAP);
    assert_eq!(state.sheaf_pool.get(sheaf).unwrap().size, 1);
}

/// Overflow retention + a single successful retry: the deferred
/// sheaf is flushed and freed exactly once.
#[test]
fn flush_rcu_free_overflow_retry_defers_and_frees_once() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let fill = state.registry.insert(test_cache(0)).unwrap();
    fill_rcu_queue(&mut state, fill);
    let (id, sheaf, base_pfn) = slot_sheaf_with_object(&mut state, &mut model, &zonelist, 804, 5);

    assert_eq!(
        flush_rcu_free(&mut state, id),
        Err(slub::slab::SlabError::RcuQueueOverflow)
    );
    assert_eq!(state.cache_sheaves[id as usize].percpu[0].rcu_free, sheaf);

    // The advances drain the backlog in blimit quanta (M-B.33);
    // the retained sheaf is untouched (still held by the slot,
    // object still in use).
    synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    while state.rcu.pending_len() != 0 {
        synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    }
    assert_eq!(state.rcu.pending_len(), 0);
    assert_eq!(state.sheaf_pool.get(sheaf).unwrap().size, 1);
    let idx = base_pfn;
    assert_eq!(slabmem::inuse(&model, idx).unwrap(), 1);

    // The single retry defers it once.
    assert!(flush_rcu_free(&mut state, id).unwrap());
    assert_eq!(
        state.cache_sheaves[id as usize].percpu[0].rcu_free,
        SHEAF_NONE
    );
    assert_eq!(state.rcu.pending_len(), 1);

    // The next grace period frees the sheaf and flushes its only
    // object exactly once.
    let gp_before = state.rcu.completed_gp;
    synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert_eq!(state.rcu.pending_len(), 0);
    assert_eq!(
        state.rcu.completed_gp,
        gp_before + 1,
        "exactly one further advance freed it"
    );
    assert!(state.sheaf_pool.get(sheaf).is_err(), "sheaf freed once");
    let idx = base_pfn;
    assert_eq!(slabmem::inuse(&model, idx).unwrap(), 0);
}

/// Nested discard progress: a grace-period callback that empties
/// a `SLAB_TYPESAFE_BY_RCU` slab nests a `free_slab_deferred`
/// `call_rcu` (sheaf.rs slab_empty ← `__slab_free`); the nested
/// entry waits for the NEXT grace period and then completes.
#[test]
fn sync_rcu_nested_slab_free_waits_next_gp() {
    nested_slab(false);
}

#[test]
fn barrier_leaves_nested_slab_for_next_gp() {
    nested_slab(true);
}

fn nested_slab(barrier: bool) {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    seed_blocks(&mut model, 805, 1);
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let mut c = test_cache(SLAB_TYPESAFE_BY_RCU);
    c.oo = KmemCacheOrderObjects { x: 2 };
    c.min = c.oo;
    let id = state.registry.insert(c).unwrap();
    let slab = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    let mut out = [0u64; 2];
    let s = *state.registry.get(id).unwrap();
    slub::slab::alloc_from_new_slab(
        &mut model,
        &mut state.node_lists[id as usize],
        &s,
        slab.base_pfn,
        &mut out,
        2,
    )
    .unwrap();
    let sheaf = state.sheaf_pool.alloc(id, 4).unwrap();
    state.sheaf_pool.get_mut(sheaf).unwrap().objects[..2].copy_from_slice(&out);
    state.sheaf_pool.get_mut(sheaf).unwrap().size = 2;
    state.cache_sheaves[id as usize].percpu[0].rcu_free = sheaf;
    assert!(flush_rcu_free(&mut state, id).unwrap());

    // GP1: the sheaf callback frees the sheaf; the object flush
    // empties the slab, whose deferred free nests into the queue.
    if barrier {
        slub::rcu::rcu_barrier(&mut state, &mut model, &zonelist).unwrap();
    } else {
        synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    }
    assert_eq!(state.rcu.completed_gp, 1);
    assert!(state.sheaf_pool.get(sheaf).is_err(), "sheaf freed in GP1");
    assert_eq!(state.rcu.pending_len(), 1, "the nested slab free waits");
    assert_eq!(
        state.rcu.pending_slice()[0].map(|(kind, _)| kind),
        Some(RcuKind::Slab(slab.base_pfn, id))
    );
    assert!(
        slabmem::is_slab(&model, slab.base_pfn),
        "the slab survives until the next grace period"
    );

    // GP2: the nested entry runs; the slab is released.
    synchronize_rcu(&mut state, &mut model, &zonelist).unwrap();
    assert_eq!(state.rcu.completed_gp, 2);
    assert_eq!(state.rcu.pending_len(), 0);
    assert!(!slabmem::is_slab(&model, slab.base_pfn));
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}

/// Callback-failure preservation: a failing callback stops the
/// grace-period dispatch, and the failed entry plus the unrun
/// remainder stay queued in FIFO order (nothing is silently
/// dropped; the failure stays loud on the next attempt).
#[test]
fn sync_rcu_callback_failure_preserves_pending_fifo() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let id = state.registry.insert(test_cache(0)).unwrap();
    // A sheaf whose single object is not in any slab (fail-loud
    // virt_to_slab) and a valid empty sheaf behind it.
    let bad = state.sheaf_pool.alloc(id, 4).unwrap();
    state.sheaf_pool.get_mut(bad).unwrap().objects[0] = ZONE_BASE + 900 * 4096;
    state.sheaf_pool.get_mut(bad).unwrap().size = 1;
    let good = state.sheaf_pool.alloc(id, 4).unwrap();
    let first = state.sheaf_pool.alloc(id, 4).unwrap();
    state.rcu.call_rcu(RcuKind::SheafNoBarn(first, id)).unwrap();
    state.rcu.call_rcu(RcuKind::SheafNoBarn(bad, id)).unwrap();
    state.rcu.call_rcu(RcuKind::SheafNoBarn(good, id)).unwrap();

    let err = synchronize_rcu(&mut state, &mut model, &zonelist);
    assert!(
        matches!(err, Err(slub::slab::SlabError::SlabNotFound(_))),
        "the flush fails loud: {err:?}"
    );
    assert_eq!(state.rcu.completed_gp, 1);
    assert_eq!(
        state.rcu.pending_slice(),
        &[
            Some((RcuKind::SheafNoBarn(bad, id), 1)),
            Some((RcuKind::SheafNoBarn(good, id), 1)),
        ],
        "the failed entry and the unrun remainder stay queued, FIFO"
    );
    assert_eq!(state.rcu.n_cbs_invoked, 1);
    assert!(state.sheaf_pool.get(bad).is_ok());
    assert!(
        state.sheaf_pool.get(good).is_ok(),
        "the unrun sheaf survives"
    );

    // The failure stays loud; the queue is never silently emptied.
    let err = synchronize_rcu(&mut state, &mut model, &zonelist);
    assert!(matches!(err, Err(slub::slab::SlabError::SlabNotFound(_))));
    assert_eq!(state.rcu.pending_len(), 2);
    assert!(state.sheaf_pool.get(good).is_ok());
}

fn seed_blocks(model: &mut Model, base: u64, n: usize) {
    for i in 0..n {
        model
            .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, base + i as u64)
            .unwrap();
    }
}

#[test]
fn current_cpu_flush_locks_and_restores_its_own_slot() {
    let mut st = SlubState::new();
    let id = st.registry.insert(test_cache(0)).unwrap();
    let a = st.sheaf_pool.alloc(id, 4).unwrap();
    let b = st.sheaf_pool.alloc(id, 4).unwrap();
    st.cache_sheaves[id as usize].percpu[0].rcu_free = a;
    st.cache_sheaves[id as usize].percpu[1].rcu_free = b;
    st.current_cpu = 1;
    st.sheaf_lock(id).unwrap();
    assert!(flush_rcu_free(&mut st, id).is_err());
    st.sheaf_unlock(id).unwrap();
    assert!(flush_rcu_free(&mut st, id).unwrap());
    assert_eq!(
        st.rcu_for_cpu_ref(1).unwrap().pending_slice()[0],
        Some((RcuKind::SheafNoBarn(b, id), 1))
    );
    assert_eq!(st.cache_sheaves[id as usize].percpu[0].rcu_free, a);
    assert!(!flush_rcu_free(&mut st, id).unwrap());
    st.cache_sheaves[id as usize].percpu[1].rcu_free = st.sheaf_pool.alloc(id, 4).unwrap();
    let saved = st.cache_sheaves[id as usize].percpu[1].rcu_free;
    for _ in 1..slub::rcu::RCU_QUEUE_CAP {
        let x = st.sheaf_pool.alloc(id, 4).unwrap();
        st.rcu_for_cpu(1)
            .unwrap()
            .call_rcu(RcuKind::SheafNoBarn(x, id))
            .unwrap();
    }
    assert_eq!(
        flush_rcu_free(&mut st, id),
        Err(slub::slab::SlabError::RcuQueueOverflow)
    );
    assert_eq!(st.cache_sheaves[id as usize].percpu[1].rcu_free, saved);
    assert_eq!(st.cpus[1].preempt_depth(), 0);
}

#[test]
fn nested_slab_callbacks_progress_at_capacity() {
    for (initial, count, direct) in [
        (31, 2, false),
        (32, 2, false),
        (32, 40, false),
        (31, 2, true),
    ] {
        let mut storage = Storage::default();
        let mut m = storage.seeded_model(0x10000);
        seed_blocks(&mut m, 805, count);
        let mut st = SlubState::new();
        let mut c = test_cache(SLAB_TYPESAFE_BY_RCU);
        c.oo.x = 1;
        c.min = c.oo;
        let id = st.registry.insert(c).unwrap();
        let sh = st.sheaf_pool.alloc(id, count as u32).unwrap();
        let mut pfns = Vec::new();
        for i in 0..count {
            let s = new_slab(
                &mut st,
                &mut m,
                &[ZONE_DMA],
                id,
                0,
                SLAB_ALLOC_DEFAULT,
                NUMA_NO_NODE,
            )
            .unwrap()
            .unwrap();
            pfns.push(s.base_pfn);
            let mut out = [0];
            slub::slab::alloc_from_new_slab(
                &mut m,
                &mut st.node_lists[id as usize],
                &c,
                s.base_pfn,
                &mut out,
                1,
            )
            .unwrap();
            st.sheaf_pool.get_mut(sh).unwrap().objects[i] = out[0];
        }
        st.sheaf_pool.get_mut(sh).unwrap().size = count as u32;
        if !direct {
            st.rcu.call_rcu(RcuKind::SheafNoBarn(sh, id)).unwrap();
        }
        for _ in usize::from(!direct)..initial {
            let x = st.sheaf_pool.alloc(id, 4).unwrap();
            st.rcu.call_rcu(RcuKind::SheafNoBarn(x, id)).unwrap();
        }
        if direct {
            // Outside callback dispatch a full inline queue extends the
            // slab-owned continuation; the flush does not need a retry.
            slub::sheaf::sheaf_flush_unused(&mut st, &mut m, id, sh).unwrap();
            assert_eq!(st.sheaf_pool.get(sh).unwrap().size, 0);
            assert_eq!(slabmem::inuse(&m, pfns[0]).unwrap(), 0);
            assert_eq!(slabmem::inuse(&m, pfns[1]).unwrap(), 0);
            slub::rcu::rcu_free_sheaf_nobarn(&mut st, &mut m, &[ZONE_DMA], sh, id).unwrap();
        } else {
            synchronize_rcu(&mut st, &mut m, &[ZONE_DMA]).unwrap();
        }
        // The continuation: the deferred slabs queued (inline or on
        // the linked chain) in retire order, stamped for the next
        // open GP. M-B.33: an advance dispatches one blimit quantum,
        // so the continuation rides BEHIND the empty-sheaf backlog
        // instead of standing alone after one full drain - the
        // FIFO-suffix snapshot preserves the original queue-content
        // and stamp pins.
        let stamp = if direct {
            st.rcu.completed_gp + 1 // the outside-dispatch deferral kicked it
        } else {
            2 // opened by the first advance's callbacks
        };
        let expected: Vec<_> = pfns
            .iter()
            .rev()
            .map(|&pfn| (RcuKind::Slab(pfn, id), stamp))
            .collect();
        let q: Vec<_> = st.rcu.pending(&m).collect::<Result<Vec<_>, _>>().unwrap();
        assert!(
            q.len() >= expected.len(),
            "the nested deferrals stayed queued"
        );
        assert_eq!(
            &q[q.len() - expected.len()..],
            &expected[..],
            "FIFO suffix: retire order, awaited-GP stamps"
        );
        assert!(st.sheaf_pool.get(sh).is_err());
        // Quantum drain to full release (the original final pins).
        while st.rcu.pending_len() != 0 {
            synchronize_rcu(&mut st, &mut m, &[ZONE_DMA]).unwrap();
        }
        assert_eq!(st.rcu.pending_len(), 0);
        assert_eq!(st.vmstat.unreclaimable_b, 0);
        for pfn in pfns {
            assert!(!slabmem::is_slab(&m, pfn), "slab released exactly once");
        }
    }
}

#[test]
fn deferred_continuation_error_preserves_new_slab_links() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 4, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    let id = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let zonelist = [ZONE_DMA];
    let first = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    let second = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    for _ in 0..slub::rcu::RCU_QUEUE_CAP {
        state.rcu.call_rcu(RcuKind::Slab(0, 0)).unwrap();
    }
    free_slab_deferred(&mut state, &mut model, id, first.base_pfn).unwrap();
    let next = slabmem::list_next(&model, second.base_pfn).unwrap();
    let prev = slabmem::list_prev(&model, second.base_pfn).unwrap();
    model
        .memmap
        .page_mut(first.base_pfn)
        .unwrap()
        .set_page_type(0);
    let result = free_slab_deferred(&mut state, &mut model, id, second.base_pfn);
    assert_eq!(
        result,
        Err(slub::slab::SlabError::SlabNotFound(first.base_pfn))
    );
    assert_eq!(slabmem::list_next(&model, second.base_pfn).unwrap(), next);
    assert_eq!(slabmem::list_prev(&model, second.base_pfn).unwrap(), prev);
}

#[test]
fn deferred_order_failure_preserves_slab_and_retry() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let id = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let alloc = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    assert_eq!(alloc.base_pfn, 800);
    free_slab_deferred(&mut state, &mut model, id, 800).unwrap();
    assert_eq!(state.rcu.pending_len(), 1);
    let head_flags = model.memmap.page(800).unwrap().flags;
    let second_flags = model.memmap.page(801).unwrap().flags;

    model.memmap.page_mut(800).unwrap().flags |= buddy::PG_HEAD;
    let second = model.memmap.page_mut(801).unwrap();
    second.flags = (second.flags & !0xff) | (buddy::free::MAX_PAGE_ORDER as u64 + 1);
    assert_eq!(
        synchronize_rcu(&mut state, &mut model, &zonelist),
        Err(slub::slab::SlabError::Buddy(
            buddy::BuddyObjError::OrderRange {
                order: buddy::free::MAX_PAGE_ORDER + 1
            }
        ))
    );
    assert!(slabmem::is_slab(&model, 800));
    assert_eq!(state.vmstat.unreclaimable_b, 4096);
    assert_eq!(state.rcu.pending_len(), 1);

    model.memmap.page_mut(800).unwrap().flags = head_flags;
    model.memmap.page_mut(801).unwrap().flags = second_flags;
    assert_eq!(synchronize_rcu(&mut state, &mut model, &zonelist), Ok(1));
    assert!(!slabmem::is_slab(&model, 800));
    assert_eq!(state.rcu.pending_len(), 0);
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}

#[test]
fn deferred_slab_pcp_failure_preserves_ownership() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let id = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let alloc = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    assert_eq!(alloc.base_pfn, 800);
    free_slab_deferred(&mut state, &mut model, id, 800).unwrap();
    assert_eq!(state.rcu.pending_len(), 1);

    model.pcp.lens[0] = 1;
    assert_eq!(
        synchronize_rcu(&mut state, &mut model, &zonelist),
        Err(slub::slab::SlabError::Buddy(
            buddy::BuddyObjError::PcpOverflow
        ))
    );
    assert!(slabmem::is_slab(&model, 800));
    assert_eq!(state.vmstat.unreclaimable_b, 4096);
    assert_eq!(state.rcu.pending_len(), 1);

    model.pcp.lens[0] = 0;
    assert_eq!(synchronize_rcu(&mut state, &mut model, &zonelist), Ok(1));
    assert!(!slabmem::is_slab(&model, 800));
    assert_eq!(state.rcu.pending_len(), 0);
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}

#[test]
fn rcu_pop_failure_preserves_queue() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(0x10000);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    let zonelist = [ZONE_DMA];
    let id = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let mut sheaves = [0u32; 32];
    for slot in &mut sheaves[..31] {
        *slot = state.sheaf_pool.alloc(id, 4).unwrap();
        state.rcu.call_rcu(RcuKind::SheafNoBarn(*slot, id)).unwrap();
    }
    state.rcu.completed_gp = 1;
    sheaves[31] = state.sheaf_pool.alloc(id, 4).unwrap();
    state
        .rcu
        .call_rcu(RcuKind::SheafNoBarn(sheaves[31], id))
        .unwrap();
    let slab = new_slab(
        &mut state,
        &mut model,
        &zonelist,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .expect("slab");
    assert_eq!(slab.base_pfn, 800);
    free_slab_deferred(&mut state, &mut model, id, 800).unwrap();
    assert_eq!(state.rcu.pending_len(), 33);
    model.memmap.page_mut(800).unwrap().set_page_type(0);

    let result = slub::rcu::rcu_barrier(&mut state, &mut model, &zonelist);
    assert_eq!(result, Err(slub::slab::SlabError::SlabNotFound(800)));
    assert_eq!(state.rcu.pending_len(), 33);
    assert_eq!(state.rcu.n_cbs_invoked, 0);
    assert!(state.sheaf_pool.get(sheaves[0]).is_ok());

    model
        .memmap
        .page_mut(800)
        .unwrap()
        .set_page_type(buddy::PGTY_SLAB);
    while state.rcu.pending_len() != 0 {
        slub::rcu::rcu_barrier(&mut state, &mut model, &zonelist).unwrap();
    }
    assert!(state.sheaf_pool.get(sheaves[0]).is_err());
    assert!(!slabmem::is_slab(&model, 800));
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}

#[test]
fn secondary_cpu_enqueue_does_not_use_bsp_queue() {
    let mut state = SlubState::new();
    state.current_cpu = 1;
    state.rcu().call_rcu(RcuKind::SheafNoBarn(7, 0)).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 1);
}

#[test]
fn offline_inline_migration_preserves_order_and_stamp_floor() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    {
        let src = state.rcu_for_cpu(1).unwrap();
        src.call_rcu(RcuKind::SheafNoBarn(11, 0)).unwrap();
        src.completed_gp = 1;
        src.call_rcu(RcuKind::SheafNoBarn(12, 0)).unwrap();
        src.completed_gp = 1;
    }
    state
        .rcu_for_cpu(0)
        .unwrap()
        .call_rcu(RcuKind::SheafNoBarn(13, 0))
        .unwrap();

    slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 42).unwrap();
    let dst = state.rcu_for_cpu_ref(0).unwrap();
    let kinds = dst
        .pending_slice()
        .iter()
        .flatten()
        .map(|(kind, _)| *kind)
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        vec![
            RcuKind::SheafNoBarn(11, 0),
            RcuKind::SheafNoBarn(13, 0),
            RcuKind::SheafNoBarn(12, 0),
            RcuKind::Barrier(42),
        ]
    );
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 0);

    state
        .rcu_for_cpu(0)
        .unwrap()
        .call_rcu(RcuKind::SheafNoBarn(14, 0))
        .unwrap();
    let last_stamp = state
        .rcu_for_cpu_ref(0)
        .unwrap()
        .pending_slice()
        .last()
        .unwrap()
        .unwrap()
        .1;
    // Migrated pending entries start over in destination's GP space (stamp 1
    // at destination completed_gp == 0), so the post-migration floor is 2.
    assert_eq!(
        last_stamp, 2,
        "later callbacks stay behind the merged token"
    );
}

#[test]
fn offline_migration_capacity_preflight_is_atomic() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state
        .rcu_for_cpu(0)
        .unwrap()
        .call_rcu(RcuKind::SheafNoBarn(1, 0))
        .unwrap();
    for cpu in [1, 2] {
        let queue = state.rcu_for_cpu(cpu).unwrap();
        for _ in 0..15 {
            queue.call_rcu(RcuKind::SheafNoBarn(7, 0)).unwrap();
        }
        state.cpu_online[cpu] = false;
    }

    assert_eq!(
        slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]),
        Err(SlabError::RcuQueueOverflow)
    );
    for cpu in [0, 1, 2] {
        let expected = if cpu == 0 { 1 } else { 15 };
        assert_eq!(
            state.rcu_for_cpu_ref(cpu).unwrap().pending_len(),
            expected,
            "capacity failure must not merge an earlier queue"
        );
    }
}

#[test]
fn rcu_barrier_migrates_offline_inline_queue() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    let cache = state.registry.insert(test_cache(0)).unwrap();
    let sheaf = state.sheaf_pool.alloc(cache, 4).unwrap();
    state
        .rcu_for_cpu(1)
        .unwrap()
        .call_rcu(RcuKind::SheafNoBarn(sheaf, cache))
        .unwrap();
    state.cpu_online[1] = false;
    // CPU0 has completed the wait, so the migrated callback can drain without
    // implicitly bringing CPU1 online.  Before migration, CPU1 instead returns
    // RcuCpuUnavailable(1) at the grace-period poll.
    state.rcu_for_cpu(0).unwrap().completed_gp = 1;

    slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    assert!(state.sheaf_pool.get(sheaf).is_err());
    for cpu in 0..slub::sheaf::NR_POSSIBLE_CPUS {
        assert_eq!(state.rcu_for_cpu_ref(cpu).unwrap().pending_len(), 0);
    }
}

struct LinkedFixture {
    cache: u32,
    source_sheaves: Vec<u32>,
    old_sheaf: Option<u32>,
    old_slab: Option<u64>,
    source_slab: u64,
}

fn make_linked_fixture(
    state: &mut SlubState,
    model: &mut Model,
    old_slab_on_destination: bool,
) -> LinkedFixture {
    seed_blocks(model, 900, 2);
    let cache = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let mut old_sheaf = None;
    let mut old_slab = None;
    if old_slab_on_destination {
        let slab = new_slab(
            state,
            model,
            &[ZONE_DMA],
            cache,
            0,
            SLAB_ALLOC_DEFAULT,
            NUMA_NO_NODE,
        )
        .unwrap()
        .unwrap();
        free_slab_deferred(state, model, cache, slab.base_pfn).unwrap();
        old_slab = Some(slab.base_pfn);
    } else {
        let sheaf = state.sheaf_pool.alloc(cache, 4).unwrap();
        state
            .rcu_for_cpu(0)
            .unwrap()
            .call_rcu(RcuKind::SheafNoBarn(sheaf, cache))
            .unwrap();
        old_sheaf = Some(sheaf);
    }

    state.current_cpu = 1;
    let mut source_sheaves = Vec::new();
    for _ in 0..slub::rcu::RCU_QUEUE_CAP {
        let sheaf = state.sheaf_pool.alloc(cache, 4).unwrap();
        state
            .rcu_for_cpu(1)
            .unwrap()
            .call_rcu(RcuKind::SheafNoBarn(sheaf, cache))
            .unwrap();
        source_sheaves.push(sheaf);
    }
    state.rcu_for_cpu(1).unwrap().completed_gp = 1;
    let slab = new_slab(
        state,
        model,
        &[ZONE_DMA],
        cache,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    free_slab_deferred(state, model, cache, slab.base_pfn).unwrap();
    LinkedFixture {
        cache,
        source_sheaves,
        old_sheaf,
        old_slab,
        source_slab: slab.base_pfn,
    }
}

fn make_slab_source(
    state: &mut SlubState,
    model: &mut Model,
    cpu: usize,
    base: u64,
) -> (u32, Vec<u64>) {
    seed_blocks(model, base, slub::rcu::RCU_QUEUE_CAP + 1);
    let cache = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    state.current_cpu = cpu;
    let mut pfns = Vec::new();
    for _ in 0..slub::rcu::RCU_QUEUE_CAP {
        let slab = new_slab(
            state,
            model,
            &[ZONE_DMA],
            cache,
            0,
            SLAB_ALLOC_DEFAULT,
            NUMA_NO_NODE,
        )
        .unwrap()
        .unwrap();
        free_slab_deferred(state, model, cache, slab.base_pfn).unwrap();
        pfns.push(slab.base_pfn);
    }
    state.rcu_for_cpu(cpu).unwrap().completed_gp = 1;
    let slab = new_slab(
        state,
        model,
        &[ZONE_DMA],
        cache,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    free_slab_deferred(state, model, cache, slab.base_pfn).unwrap();
    pfns.push(slab.base_pfn);
    (cache, pfns)
}

fn make_sheaf_source(
    state: &mut SlubState,
    model: &mut Model,
    cpu: usize,
    base: u64,
) -> (u32, Vec<u32>, u64) {
    seed_blocks(model, base, 1);
    let cache = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    state.current_cpu = cpu;
    let mut sheaves = Vec::new();
    for _ in 0..slub::rcu::RCU_QUEUE_CAP {
        let sheaf = state.sheaf_pool.alloc(cache, 4).unwrap();
        state
            .rcu_for_cpu(cpu)
            .unwrap()
            .call_rcu(RcuKind::SheafNoBarn(sheaf, cache))
            .unwrap();
        sheaves.push(sheaf);
    }
    let slab = new_slab(
        state,
        model,
        &[ZONE_DMA],
        cache,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    free_slab_deferred(state, model, cache, slab.base_pfn).unwrap();
    (cache, sheaves, slab.base_pfn)
}

fn pending_kinds(state: &SlubState, model: &Model, cpu: usize) -> Vec<(RcuKind, u64)> {
    state
        .rcu_for_cpu_ref(cpu)
        .unwrap()
        .pending_with_context(slub::rcu::RcuContext::new(model, &state.rcu_barriers))
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}

#[test]
fn offline_linked_migration_retains_slab_chain() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    seed_blocks(&mut model, 900, 1);
    let mut state = SlubState::new();
    let cache = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let queue = state.rcu_for_cpu(1).unwrap();
    for _ in 0..slub::rcu::RCU_QUEUE_CAP {
        queue.call_rcu(RcuKind::SheafNoBarn(7, cache)).unwrap();
    }
    state.current_cpu = 1;
    let slab = new_slab(
        &mut state,
        &mut model,
        &[ZONE_DMA],
        cache,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    free_slab_deferred(&mut state, &mut model, cache, slab.base_pfn).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 33);
    state.cpu_online[1] = false;

    slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 42).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 0);
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 34);
    assert!(slabmem::is_slab(&model, slab.base_pfn));
}

#[test]
fn offline_linked_migration_orders_and_drains_real_callbacks() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    let fixture = make_linked_fixture(&mut state, &mut model, true);
    state.cpu_online[1] = false;

    slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 42).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 0);
    let entries = pending_kinds(&state, &model, 0);
    assert_eq!(entries.len(), 35);
    for (index, sheaf) in fixture.source_sheaves.iter().enumerate() {
        assert_eq!(
            entries[index].0,
            RcuKind::SheafNoBarn(*sheaf, fixture.cache)
        );
    }
    assert_eq!(
        entries[32].0,
        RcuKind::Slab(fixture.old_slab.unwrap(), fixture.cache)
    );
    assert_eq!(
        entries[33].0,
        RcuKind::Slab(fixture.source_slab, fixture.cache)
    );
    assert_eq!(entries[34].0, RcuKind::Barrier(42));

    slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    for sheaf in fixture.source_sheaves {
        assert!(state.sheaf_pool.get(sheaf).is_err());
    }
    assert!(!slabmem::is_slab(&model, fixture.old_slab.unwrap()));
    assert!(!slabmem::is_slab(&model, fixture.source_slab));
    for cpu in 0..slub::sheaf::NR_POSSIBLE_CPUS {
        assert_eq!(state.rcu_for_cpu_ref(cpu).unwrap().pending_len(), 0);
    }
    assert!(state.rcu_barriers.iter().all(|node| !node.in_use));
}

#[test]
fn offline_linked_migration_rolls_back_and_retries() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    let fixture = make_linked_fixture(&mut state, &mut model, false);
    state.cpu_online[1] = false;
    let source_before = pending_kinds(&state, &model, 1);
    let destination_before = pending_kinds(&state, &model, 0);

    assert_eq!(
        slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 42),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(pending_kinds(&state, &model, 1), source_before);
    assert_eq!(pending_kinds(&state, &model, 0), destination_before);
    assert!(state.rcu_barriers.iter().all(|node| !node.in_use));

    // Remove the destination's inline sheaf, which was the callback that
    // could not be represented beyond the inline bound.  The original source
    // chain is unchanged and can now be retried without a duplicate token.
    state.current_cpu = 0;
    synchronize_rcu(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    assert!(state.sheaf_pool.get(fixture.old_sheaf.unwrap()).is_err());
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);

    slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 42).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 0);
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 34);
    slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    for sheaf in fixture.source_sheaves {
        assert!(state.sheaf_pool.get(sheaf).is_err());
    }
    assert!(!slabmem::is_slab(&model, fixture.source_slab));
    assert!(state.rcu_barriers.iter().all(|node| !node.in_use));
}

#[test]
fn offline_linked_migration_multiple_sources_is_atomic_and_drains() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(2048);
    let mut state = SlubState::new();
    let (_cache1, pfns1) = make_slab_source(&mut state, &mut model, 1, 100);
    let (_cache2, pfns2) = make_slab_source(&mut state, &mut model, 2, 200);
    state.cpu_online[1] = false;
    state.cpu_online[2] = false;

    slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    for pfn in pfns1.into_iter().chain(pfns2) {
        assert!(!slabmem::is_slab(&model, pfn), "slab {pfn} released once");
    }
    for cpu in 0..slub::sheaf::NR_POSSIBLE_CPUS {
        assert_eq!(state.rcu_for_cpu_ref(cpu).unwrap().pending_len(), 0);
    }
    assert!(state.rcu_barriers.iter().all(|node| !node.in_use));
}

#[test]
fn offline_linked_migration_later_failure_is_atomic_and_retryable() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(2048);
    let mut state = SlubState::new();
    let (_cache1, pfns1) = make_slab_source(&mut state, &mut model, 1, 100);
    let (_cache2, sheaves2, slab2) = make_sheaf_source(&mut state, &mut model, 2, 200);
    state.cpu_online[1] = false;
    state.cpu_online[2] = false;
    let source1_before = pending_kinds(&state, &model, 1);
    let source2_before = pending_kinds(&state, &model, 2);

    assert_eq!(
        slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(pending_kinds(&state, &model, 1), source1_before);
    assert_eq!(pending_kinds(&state, &model, 2), source2_before);
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);
    assert!(state.rcu_barriers.iter().all(|node| !node.in_use));

    // Migrate the later source through the real offline caller into CPU0,
    // then drain there.  This does not invent startup for offline CPU2.
    slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 2, 0, 43).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(2).unwrap().pending_len(), 0);
    state.current_cpu = 0;
    while state.rcu_for_cpu_ref(0).unwrap().pending_len() != 0 {
        synchronize_rcu(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    }
    for sheaf in sheaves2 {
        assert!(state.sheaf_pool.get(sheaf).is_err());
    }
    assert!(!slabmem::is_slab(&model, slab2));

    slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    for pfn in pfns1 {
        assert!(!slabmem::is_slab(&model, pfn));
    }
    for cpu in 0..slub::sheaf::NR_POSSIBLE_CPUS {
        assert_eq!(state.rcu_for_cpu_ref(cpu).unwrap().pending_len(), 0);
    }
    assert!(state.rcu_barriers.iter().all(|node| !node.in_use));
}

#[test]
fn offline_migration_rejects_duplicate_slab_ownership() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    seed_blocks(&mut model, 900, 1);
    let mut state = SlubState::new();
    let cache = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let slab = new_slab(
        &mut state,
        &mut model,
        &[ZONE_DMA],
        cache,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    free_slab_deferred(&mut state, &mut model, cache, slab.base_pfn).unwrap();
    state
        .rcu_for_cpu(1)
        .unwrap()
        .call_rcu(RcuKind::Slab(slab.base_pfn, cache))
        .unwrap();
    state.cpu_online[1] = false;
    let destination_before = pending_kinds(&state, &model, 0);
    let source_before = pending_kinds(&state, &model, 1);

    assert_eq!(
        slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]),
        Err(SlabError::ListCorrupt(slab.base_pfn))
    );
    assert_eq!(pending_kinds(&state, &model, 0), destination_before);
    assert_eq!(pending_kinds(&state, &model, 1), source_before);
}

fn prepare_stamp_migration(state: &mut SlubState, completed_gp: u64) {
    state.rcu_for_cpu(0).unwrap().completed_gp = completed_gp;
    let queue = state.rcu_for_cpu(1).unwrap();
    queue.completed_gp = completed_gp;
    queue.call_rcu(RcuKind::SheafNoBarn(7, 0)).unwrap();
    state.cpu_online[1] = false;
}

#[test]
fn migration_stamp_floor_accepts_max_minus_one() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    prepare_stamp_migration(&mut state, u64::MAX - 2);

    slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 42).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 0);
    let entries = pending_kinds(&state, &model, 0);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].0, RcuKind::SheafNoBarn(7, 0));
    assert_eq!(entries[0].1, u64::MAX - 1);
    assert_eq!(entries[1].0, RcuKind::Barrier(42));
    assert_eq!(entries[1].1, u64::MAX - 1);
}

#[test]
fn migration_stamp_overflow_rolls_back() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    prepare_stamp_migration(&mut state, u64::MAX - 1);
    let before = pending_kinds(&state, &model, 1);

    assert_eq!(
        slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 42),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(pending_kinds(&state, &model, 1), before);
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);
    assert!(state.rcu_barriers.iter().all(|node| !node.in_use));
}

#[test]
fn migration_barrier_pool_capacity_is_atomic() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    state.cpu_online[1] = false;
    for i in 0..64u64 {
        state
            .rcu_for_cpu(1)
            .unwrap()
            .call_rcu(RcuKind::Barrier(1000 + i))
            .unwrap();
        slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 42 + i).unwrap();
    }
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 128);
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 0);
    let destination_before = pending_kinds(&state, &model, 0);

    state
        .rcu_for_cpu(1)
        .unwrap()
        .call_rcu(RcuKind::Barrier(2000))
        .unwrap();
    let source_before = pending_kinds(&state, &model, 1);
    assert_eq!(
        slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 999),
        Err(SlabError::RcuQueueOverflow)
    );
    assert_eq!(pending_kinds(&state, &model, 0), destination_before);
    assert_eq!(pending_kinds(&state, &model, 1), source_before);

    state.current_cpu = 0;
    while state.rcu_for_cpu_ref(0).unwrap().pending_len() != 0 {
        synchronize_rcu(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    }
    assert!(state.rcu_barriers.iter().all(|node| !node.in_use));
    slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 999).unwrap();
    slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    for cpu in 0..slub::sheaf::NR_POSSIBLE_CPUS {
        assert_eq!(state.rcu_for_cpu_ref(cpu).unwrap().pending_len(), 0);
    }
}

#[test]
fn offline_linked_migration_malformed_chain_is_atomic_and_retryable() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(2048);
    let mut state = SlubState::new();
    let (_cache1, pfns1) = make_slab_source(&mut state, &mut model, 1, 100);
    let (_cache2, pfns2) = make_slab_source(&mut state, &mut model, 2, 200);
    state.cpu_online[1] = false;
    state.cpu_online[2] = false;
    let source1_before = pending_kinds(&state, &model, 1);
    let source2_before = pending_kinds(&state, &model, 2);
    let malformed = *pfns2.last().unwrap();
    model.memmap.page_mut(malformed).unwrap().set_page_type(0);

    assert_eq!(
        slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]),
        Err(SlabError::SlabNotFound(malformed))
    );
    assert_eq!(pending_kinds(&state, &model, 1), source1_before);
    assert_eq!(state.rcu_for_cpu_ref(2).unwrap().pending_len(), 33);
    assert_eq!(state.rcu_for_cpu_ref(0).unwrap().pending_len(), 0);

    model
        .memmap
        .page_mut(malformed)
        .unwrap()
        .set_page_type(buddy::PGTY_SLAB);
    assert_eq!(pending_kinds(&state, &model, 2), source2_before);
    slub::rcu::rcu_barrier(&mut state, &mut model, &[ZONE_DMA]).unwrap();
    for pfn in pfns1.into_iter().chain(pfns2) {
        assert!(!slabmem::is_slab(&model, pfn));
    }
    for cpu in 0..slub::sheaf::NR_POSSIBLE_CPUS {
        assert_eq!(state.rcu_for_cpu_ref(cpu).unwrap().pending_len(), 0);
    }
}

#[test]
fn offline_migration_destination_failure_rolls_back_and_retries() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    seed_blocks(&mut model, 900, 1);
    let mut state = SlubState::new();
    let cache = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let slab = new_slab(
        &mut state,
        &mut model,
        &[ZONE_DMA],
        cache,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    free_slab_deferred(&mut state, &mut model, cache, slab.base_pfn).unwrap();
    state
        .rcu_for_cpu(1)
        .unwrap()
        .call_rcu(RcuKind::SheafNoBarn(7, cache))
        .unwrap();
    state.cpu_online[1] = false;
    let source_before = pending_kinds(&state, &model, 1);
    let destination_before = pending_kinds(&state, &model, 0);
    model
        .memmap
        .page_mut(slab.base_pfn)
        .unwrap()
        .set_page_type(0);

    assert_eq!(
        slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 42),
        Err(SlabError::SlabNotFound(slab.base_pfn))
    );
    assert_eq!(pending_kinds(&state, &model, 1), source_before);
    assert_eq!(pending_kinds(&state, &model, 0), destination_before);
    assert!(state.rcu_barriers.iter().all(|node| !node.in_use));

    model
        .memmap
        .page_mut(slab.base_pfn)
        .unwrap()
        .set_page_type(buddy::PGTY_SLAB);
    slub::rcu::migrate_rcu_callbacks(&mut state, &mut model, 1, 0, 42).unwrap();
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 0);
    let entries = pending_kinds(&state, &model, 0);
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].0, RcuKind::Slab(slab.base_pfn, cache));
    assert_eq!(entries[1].0, RcuKind::SheafNoBarn(7, cache));
    assert_eq!(entries[2].0, RcuKind::Barrier(42));
}
