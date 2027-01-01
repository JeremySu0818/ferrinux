// SPDX-License-Identifier: GPL-2.0-only
//! IRQ/NOLOCK deferral (mm/slub.c:6557-6587, 6509-6555,
//! 6193-6317, 6903-6960): `defer_free` + `deferred_percpu_work_fn` +
//! `kfree_nolock` (+ the `rcu_sheaves` producer leg of
//! `__kfree_rcu_sheaf`, whose family lands in [`crate::free`]).
//!
//! Upstream, `kfree_nolock` may run from IRQ/NMI context, where
//! `__slab_free` may take sleeping locks. It therefore tries the
//! lockless `free_to_pcs(s, x, allow_spin=false)` fast path and,
//! on decline, links the object onto the per-CPU
//! `deferred_percpu_work.objects` llist via its freepointer
//! (`head + s->offset`). The first `llist_add` queues the
//! per-CPU `irq_work`; `deferred_percpu_work_fn` drains the
//! list at IRQ exit, clears each freepointer, and calls
//! `__slab_free` for each object.
//!
//! `__kfree_rcu_sheaf` (slub.c:6287-6301) feeds the SAME work from
//! a second queue: with `!allow_spin && irqs_disabled()`, a detached
//! FULL rcu_free sheaf goes onto `dpw->rcu_sheaves` (linking
//! `sheaf->llnode`) instead of the direct
//! `call_rcu(&sheaf->rcu_head, rcu_free_sheaf)`; the drain leg
//! (6550-6552) enqueues each sheaf into the RCU callback queue
//! exactly as the direct arm does. All THREE queues share the ONE
//! `irq_work`: `llist_add` queues it on its queue's WAS-EMPTY
//! return only — both queues share the same PENDING and BUSY bits.
//!
//! `deferred_percpu_work` is a `DEFINE_PER_CPU` instance
//! (slub.c:4123-4127): the model keeps one [`DeferredWork`] per
//! [`NR_POSSIBLE_CPUS`] slot, indexed by the current cpu (the
//! `this_cpu_ptr` resolution). The delivery
//! ([`run_deferred_work`]) models the scripted IRQ exit: it runs
//! only when the work is pending, clears the flag BEFORE the body
//! (the irq-work machinery pre-clears the queued state — the C
//! harness's `M` handler the same), drains `objects` then
//! `rcu_sheaves` (the pin's order), each queue in llist order
//! (most-recent-first — `llist_add` prepends, so the drain runs the
//! newest deferral FIRST). The queue holds `(cache_id, object)`
//! pairs / `(cache_id, sheaf_id)` pairs; the freepointer link is
//! materialized on drain (cleared to NULL before `__slab_free`, as
//! upstream does) and the sheaf `llnode` link is modeled by the
//! queue slot itself (the pool-id identity, §3.13 point 8).
//! `objects_by_rcu` / `kvfree_call_rcu` remains out of slice: its
//! only producer `defer_kfree_rcu` feeds the BATCHED kvfree_rcu
//! subsystem (docs/design/irq-recheck.md §5;
//! docs/inventory/08-functional-obligations.md). Overflow fails
//! loud instead of dropping work silently.

use buddy::BuddyObjModel;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::free::{can_free_to_pcs, free_to_pcs};
use crate::rcu::RcuKind;
use crate::sheaf::{
    __slab_free_with_commit, cache_snapshot, virt_to_slab, DetachedFreelist, SlabFreeState,
    SlubState, NR_POSSIBLE_CPUS,
};
use crate::slab::{object_index, SlabError};

/// The `deferred_percpu_work` queue bounds (the upstream lllists
/// are unbounded; the model fails loud past this). The objects and
/// rcu_sheaves queues share the bound value, not the storage.
pub const DEFER_QUEUE_CAP: usize = 64;

/// The mutable queue state.  It is never accessed without the queue lock.
struct DeferredQueueState {
    queue: [Option<(u32, u64)>; DEFER_QUEUE_CAP],
    len: usize,
    sheaves: [Option<(u32, u64)>; DEFER_QUEUE_CAP],
    slen: usize,
    // Detach once per delivery at the start of the sheaf leg, after objects.
    // On failure the remaining stack belongs to the next retry.
    sheaf_batch: [Option<(u32, u64)>; DEFER_QUEUE_CAP],
    batch_len: usize,
    sheaf_started: bool,
    /// The object batch detached for the current delivery.  Entries stay
    /// owned here until their individual free succeeds.
    objects_processing: [Option<(u32, u64)>; DEFER_QUEUE_CAP],
    objects_processing_len: usize,
    objects_processing_index: usize,
    /// Whether the current object entry has been claimed for completion.
    object_delivery_pending: bool,
    /// Whether the current sheaf entry has been claimed for completion.
    sheaf_delivery_pending: bool,
    /// Whether this per-CPU work item has an active delivery owner.
    delivery_active: bool,
}

/// The BSP-model `deferred_percpu_work` (slub.c:4113-4127) for ONE
/// cpu — `SlubState::deferred` carries one per possible cpu.
///
/// Queue state is protected by `lock`; the IRQ-work flags remain atomic.
/// Drain results and sheaf identities are copied, so no reference into
/// `state` escapes a locked operation.
pub struct DeferredWork {
    state: UnsafeCell<DeferredQueueState>,
    lock: AtomicBool,
    work: irq_work::IrqWork,
}

// SAFETY: `state` is accessed only while `lock` is held by `guard`.
// Every public operation returns an owned value, never a reference into
// `state`; `work` is atomic and lock acquisition/release provides the
// required ordering.  Thus shared references cannot alias a mutable queue
// state or expose an unprotected reference to it.
#[allow(unsafe_code)]
unsafe impl Sync for DeferredWork {}

struct DeferredGuard<'a> {
    work: &'a DeferredWork,
}

impl Drop for DeferredGuard<'_> {
    fn drop(&mut self) {
        self.work.lock.store(false, Ordering::Release);
    }
}

#[allow(unsafe_code)]
impl DeferredWork {
    pub const fn new() -> Self {
        Self {
            state: UnsafeCell::new(DeferredQueueState {
                queue: [None; DEFER_QUEUE_CAP],
                len: 0,
                sheaves: [None; DEFER_QUEUE_CAP],
                slen: 0,
                sheaf_batch: [None; DEFER_QUEUE_CAP],
                batch_len: 0,
                sheaf_started: false,
                objects_processing: [None; DEFER_QUEUE_CAP],
                objects_processing_len: 0,
                objects_processing_index: 0,
                object_delivery_pending: false,
                sheaf_delivery_pending: false,
                delivery_active: false,
            }),
            lock: AtomicBool::new(false),
            work: irq_work::IrqWork::new(),
        }
    }

    fn guard(&self) -> DeferredGuard<'_> {
        while self
            .lock
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
        DeferredGuard { work: self }
    }

    /// The number of objects awaiting `deferred_percpu_work_fn`.
    pub fn pending_len(&self) -> usize {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &*self.state.get() };
        state.len + (state.objects_processing_len - state.objects_processing_index)
    }

    /// The number of sheaves awaiting the `rcu_sheaves` drain leg,
    /// including the entry currently owned by delivery.
    pub fn sheaf_pending_len(&self) -> usize {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &*self.state.get() };
        state.slen + state.batch_len
    }

    /// Whether the `irq_work` is queued (a drain is owed).
    pub fn irq_work_queued(&self) -> bool {
        self.work.pending()
    }

    /// Elect the sole delivery consumer for this per-CPU work item.  The
    /// queue lock makes the active-owner check and the pending detach one
    /// serialized election, including when a producer re-claims during a
    /// callback.
    pub fn begin_delivery(&self) -> bool {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &mut *self.state.get() };
        if state.delivery_active || !self.work.begin() {
            return false;
        }
        state.delivery_active = true;
        state.sheaf_started = false;
        true
    }

    /// Re-arm irq_work after a failed delivery while retaining queued work.
    pub fn rearm_delivery(&self) {
        let _guard = self.guard();
        self.work.claim();
    }

    /// Complete the elected delivery while preserving a concurrent re-claim.
    pub fn finish_delivery(&self) {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &mut *self.state.get() };
        assert!(state.delivery_active, "delivery finish without an owner");
        self.work.finish();
        state.object_delivery_pending = false;
        state.sheaf_delivery_pending = false;
        state.delivery_active = false;
    }

    /// Clear irq-work's BUSY transition without releasing the delivery
    /// owner.  The owner remains responsible for restoring IRQ state before
    /// [`DeferredWork::release_delivery`] permits the next election.
    pub fn finish_irq_work(&self) {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &mut *self.state.get() };
        assert!(state.delivery_active, "irq-work finish without an owner");
        self.work.finish();
    }

    /// Release the active owner after IRQ state has been restored.
    pub fn release_delivery(&self) {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &mut *self.state.get() };
        assert!(state.delivery_active, "delivery release without an owner");
        state.object_delivery_pending = false;
        state.sheaf_delivery_pending = false;
        state.delivery_active = false;
    }

    /// `llist_add(head + s->offset, &dpw->objects)` (slub.c:6565):
    /// prepend the object; returns true iff the list was empty,
    /// which is the `irq_work_queue` condition. Fail-loud on
    /// overflow.
    pub fn llist_add(&self, cache_id: u32, object: u64) -> Result<bool, SlabError> {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &mut *self.state.get() };
        if state.len >= DEFER_QUEUE_CAP {
            return Err(SlabError::DeferredQueueOverflow);
        }
        let was_empty = state.len == 0;
        state.queue[state.len] = Some((cache_id, object));
        state.len += 1;
        if was_empty {
            self.work.claim();
        }
        Ok(was_empty)
    }

    /// `llist_add(&rcu_sheaf->llnode, &dpw->rcu_sheaves)`
    /// (slub.c:6296): prepend the sheaf; returns true iff the list
    /// was empty, which is the `irq_work_queue` condition. Fail-loud
    /// on overflow.
    pub fn llist_add_sheaf(&self, cache_id: u32, sheaf_id: u64) -> Result<bool, SlabError> {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &mut *self.state.get() };
        if state.slen >= DEFER_QUEUE_CAP {
            return Err(SlabError::SheafDeferQueueOverflow);
        }
        let was_empty = state.slen == 0;
        state.sheaves[state.slen] = Some((cache_id, sheaf_id));
        state.slen += 1;
        if was_empty {
            self.work.claim();
        }
        Ok(was_empty)
    }

    /// Detach the active object list into the owned delivery batch.  A
    /// previous failed batch is resumed instead of being replaced.  The
    /// caller must hold the delivery election from `IrqWork::begin`.
    pub fn begin_object_batch(&self) {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &mut *self.state.get() };
        if state.objects_processing_len != 0 {
            // Election consumed the coalesced wakeup for both the retry
            // and any arrivals. This pass can only drain the retry.
            if state.len != 0 {
                self.work.claim();
            }
            return;
        }
        let n = state.len;
        for i in 0..n {
            state.objects_processing[n - 1 - i] = state.queue[i].take();
        }
        state.queue = [None; DEFER_QUEUE_CAP];
        state.len = 0;
        state.objects_processing_len = n;
        state.objects_processing_index = 0;
        state.object_delivery_pending = false;
    }

    /// Claim the current object in the owned delivery batch.  The index
    /// advances only after a successful free; repeated peeks retain the same
    /// ownership until that completion.
    pub fn take_object_for_delivery(&self) -> Option<(u32, u64)> {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &mut *self.state.get() };
        if state.objects_processing_index >= state.objects_processing_len {
            return None;
        }
        let entry = state.objects_processing[state.objects_processing_index];
        if entry.is_some() {
            state.object_delivery_pending = true;
        }
        entry
    }

    /// Record a successful object free and advance the batch cursor.
    ///
    /// # Panics
    /// Panics if the caller has not claimed the current entry.  Retiring an
    /// unclaimed entry would silently lose deferred work.
    pub fn finish_object_delivery(&self) {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the queue lock for this access.
        let state = unsafe { &mut *self.state.get() };
        assert!(
            state.object_delivery_pending,
            "object delivery finish without a claimed entry"
        );
        assert!(
            state.objects_processing_index < state.objects_processing_len,
            "object delivery cursor out of range"
        );
        state.object_delivery_pending = false;
        state.objects_processing_index += 1;
        if state.objects_processing_index == state.objects_processing_len {
            state.objects_processing = [None; DEFER_QUEUE_CAP];
            state.objects_processing_len = 0;
            state.objects_processing_index = 0;
        }
    }

    /// The elected consumer detaches the entire list on its first peek
    /// (slub.c:6552). Later arrivals stay on the active list for a new IRQ.
    /// A returned entry remains claimed until its successful hand-off.
    pub fn take_sheaf_for_delivery(&self) -> Option<(u32, u64)> {
        let _guard = self.guard();
        // SAFETY: the queue lock protects both stacks and the batch boundary.
        let state = unsafe { &mut *self.state.get() };
        if !state.sheaf_started {
            state.sheaf_started = true;
            if state.batch_len == 0 {
                core::mem::swap(&mut state.sheaves, &mut state.sheaf_batch);
                state.batch_len = core::mem::take(&mut state.slen);
            } else if state.slen != 0 {
                // As with objects, the retry consumed the arrivals' wakeup.
                self.work.claim();
            }
        }
        let top = state.batch_len.checked_sub(1)?;
        let entry = state.sheaf_batch[top];
        if entry.is_some() {
            state.sheaf_delivery_pending = true;
        }
        entry
    }

    /// Retire only the successful RCU hand-off. An error retains the
    /// current sheaf and every older entry in the detached list.
    ///
    /// # Panics
    /// Panics if no entry is currently claimed, including a duplicate finish.
    pub fn finish_sheaf_delivery(&self) {
        let _guard = self.guard();
        // SAFETY: the queue lock protects the detached stack.
        let state = unsafe { &mut *self.state.get() };
        assert!(
            state.sheaf_delivery_pending,
            "sheaf delivery finish without a claimed entry"
        );
        assert!(state.batch_len != 0, "sheaf delivery batch is empty");
        state.sheaf_delivery_pending = false;
        state.batch_len -= 1;
        state.sheaf_batch[state.batch_len] = None;
    }
}

impl Default for DeferredWork {
    fn default() -> Self {
        Self::new()
    }
}

impl core::fmt::Debug for DeferredWork {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // Do not inspect `state` without its lock.  The atomic work flags
        // are sufficient for this diagnostic view.
        f.debug_struct("DeferredWork")
            .field("work", &self.work)
            .finish()
    }
}

fn require_cpu(cpu: usize) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        Err(SlabError::CpuOutOfRange(cpu))
    } else {
        Ok(())
    }
}

/// `defer_free(s, head)` for an explicit `this_cpu_ptr` target.  The
/// object joins that CPU's `deferred_percpu_work.objects` queue and the
/// first add queues its irq_work.  The preemption bracket uses the same
/// target CPU and is restored on both success and overflow.
pub fn defer_free_on_cpu(
    state: &SlubState,
    cpu: usize,
    cache_id: u32,
    object: u64,
) -> Result<bool, SlabError> {
    require_cpu(cpu)?;
    state.cpus[cpu].add_preempt_depth()?;
    let queued = state.deferred[cpu].llist_add(cache_id, object);
    state.cpus[cpu].sub_preempt_depth();
    queued
}

/// `defer_free(s, head)` (slub.c:6557-6568) on the CURRENT cpu.
pub fn defer_free(state: &mut SlubState, cache_id: u32, object: u64) -> Result<bool, SlabError> {
    let cpu = state.current_cpu;
    defer_free_on_cpu(state, cpu, cache_id, object)
}

/// The `__kfree_rcu_sheaf` defer arm for an explicit `this_cpu_ptr`
/// target.  No additional preemption disable is added, matching the pin.
pub fn defer_rcu_sheaf_on_cpu(
    state: &SlubState,
    cpu: usize,
    cache_id: u32,
    sheaf_id: u64,
) -> Result<bool, SlabError> {
    require_cpu(cpu)?;
    state.deferred[cpu].llist_add_sheaf(cache_id, sheaf_id)
}

/// The `__kfree_rcu_sheaf` defer arm (slub.c:6294-6298) on the CURRENT
/// cpu.  The object and sheaf queues share the target CPU's irq_work.
pub fn defer_rcu_sheaf(
    state: &mut SlubState,
    cache_id: u32,
    sheaf_id: u64,
) -> Result<bool, SlabError> {
    let cpu = state.current_cpu;
    defer_rcu_sheaf_on_cpu(state, cpu, cache_id, sheaf_id)
}

/// `run_deferred_work` for an explicit `this_cpu_ptr` target.  Queue and IRQ
/// state are selected by `cpu`; the global `current_cpu` is not changed.
/// This keeps producer contexts independent while delivery remains serialized.
pub fn run_deferred_work_on_cpu(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cpu: usize,
    zonelist: &[usize],
) -> Result<(usize, usize), SlabError> {
    require_cpu(cpu)?;
    run_deferred_work_inner(state, model, cpu, zonelist)
}

/// `deferred_percpu_work_fn(work)` (slub.c:6509-6555) as the
/// scripted IRQ-exit DELIVERY: when the work is queued (the pin's
/// `irq_work` invariant — the fn runs from the work, which only
/// exists after an `llist_add`-was-empty), clear the queued flag
/// (the irq-work machinery's pre-clear, the harness `M` handler)
/// and run the body: drain `objects` (most recent first) — clear
/// each freepointer and `__slab_free` each as a single-object
/// chain — then drain `rcu_sheaves` (most recent first), each
/// enqueued as [`RcuKind::Sheaf`] (the pin's
/// `call_rcu(&sheaf->rcu_head, rcu_free_sheaf)` — the
/// `rcu_free_sheaf` BARN callback, distinct from `flush_rcu_free`'s
/// `SheafNoBarn`, slub.c:4149). The `objs_by_rcu` loop is the
/// dead leg (module header). Returns the per-queue drained counts.
///
/// Model discipline (recorded): on a `call_rcu` overflow the
/// failed sheaf entry and the unrun remainder STAY queued (the
/// [`crate::rcu`] retention convention — the pin's `call_rcu` is
/// infallible) and the queued flag is RE-ARMED (the model's
/// deviation: the pin cannot fail, so no pin state re-queues —
/// without the re-arm the surviving entries would never deliver).
/// `run_deferred_work` on the CURRENT cpu.  Existing callers use the same
/// explicit-CPU queue and IRQ path without changing the global context.
pub fn run_deferred_work(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
) -> Result<(usize, usize), SlabError> {
    let cpu = state.current_cpu;
    run_deferred_work_on_cpu(state, model, cpu, zonelist)
}

/// Route slow-free RCU deferrals to the delivery CPU without changing the
/// caller's `current_cpu` execution context.
struct CpuFreeState<'a> {
    state: &'a mut SlubState,
    cpu: usize,
}

impl crate::sheaf::sealed::Sealed for CpuFreeState<'_> {}

impl SlabFreeState for CpuFreeState<'_> {
    fn cache_snapshot(&self, cache_id: u32) -> Result<crate::cache::KmemCache, SlabError> {
        cache_snapshot(self.state, cache_id)
    }

    fn node_lists(&mut self) -> &mut [crate::slab::NodeLists; crate::slab::CACHE_CAP] {
        &mut self.state.node_lists
    }

    fn rcu(&mut self) -> &mut crate::rcu::RcuQueue {
        self.state
            .rcu_for_cpu(self.cpu)
            .expect("deferred delivery CPU out of range")
    }

    fn defer_slab_rcu(
        &mut self,
        model: &mut BuddyObjModel<'_>,
        pfn: u64,
        cache_id: u32,
    ) -> Result<(), SlabError> {
        let (queue, barriers) = self.state.rcu_and_barriers(self.cpu)?;
        queue.defer_slab_ctx(
            pfn,
            cache_id,
            &mut crate::rcu::RcuContextMut::new(model, barriers),
        )
    }

    fn validate_slab_defer_rcu(
        &mut self,
        model: &BuddyObjModel<'_>,
        pfn: u64,
    ) -> Result<(), SlabError> {
        let (queue, barriers) = self.state.rcu_and_barriers(self.cpu)?;
        let context = crate::rcu::RcuContext::new(model, barriers);
        queue.validate_slab_defer_ctx(pfn, &context)
    }

    fn vmstat(&mut self) -> &mut crate::slab::SlabVmstat {
        &mut self.state.vmstat
    }

    fn record_restore_error(&self, error: SlabError) {
        self.state.set_restore_error(error);
    }
}

/// Complete irq_work cleanup and restore IRQ state on every exit, including
/// unwinding, for serialized `run_deferred_work_on_cpu`.
struct DeferredDeliveryGuard<'a> {
    state: &'a mut SlubState,
    cpu: usize,
    saved_irq: bool,
    rearm: bool,
}

impl Drop for DeferredDeliveryGuard<'_> {
    fn drop(&mut self) {
        if self.rearm {
            self.state.deferred[self.cpu].rearm_delivery();
        }
        self.state.deferred[self.cpu].finish_irq_work();
        self.state.cpus[self.cpu].restore_interrupts_enabled(self.saved_irq);
        self.state.deferred[self.cpu].release_delivery();
    }
}

fn run_deferred_work_inner(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cpu: usize,
    _zonelist: &[usize],
) -> Result<(usize, usize), SlabError> {
    if !state.deferred[cpu].begin_delivery() {
        return Ok((0, 0));
    }
    let saved_irq = state.cpus[cpu].replace_interrupts_enabled(false);
    let mut guard = DeferredDeliveryGuard {
        state,
        cpu,
        saved_irq,
        rearm: true,
    };
    let result = deferred_percpu_work_fn(&mut *guard.state, model, cpu);
    guard.rearm = result.is_err();
    result
}

/// Deliver one detached object through the production free operation.
pub fn deliver_object(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    _cache_id: u32,
    object: u64,
) -> Result<(), SlabError> {
    let cpu = state.current_cpu;
    free_deferred_object(state, model, cpu, object, &mut false)
}

pub(crate) fn deliver_queued_object(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cpu: usize,
    object: u64,
) -> Result<(), SlabError> {
    let mut committed = false;
    let result = free_deferred_object(state, model, cpu, object, &mut committed);
    // Once the pair exchange publishes the object, even a later list
    // or discard error cannot give it back to the delivery owner.
    if committed {
        state.deferred[cpu].finish_object_delivery();
    }
    result
}

fn free_deferred_object(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cpu: usize,
    object: u64,
    committed: &mut bool,
) -> Result<(), SlabError> {
    require_cpu(cpu)?;
    let base_pfn = virt_to_slab(model, object)?;
    // The queue holds the object start, not an embedded llist_node.
    // As in deferred_percpu_work_fn the slab supplies the live layout.
    let cache_id = crate::slabmem::cache_id(model, base_pfn)?;
    let s = cache_snapshot(state, cache_id)?;
    let obj_idx = object_index(base_pfn, s.size, object)?;
    // `set_freepointer(s, x, NULL)`: the llist link must not survive into
    // the freelist (upstream: avoid false "Freepointer corruption" detection).
    crate::slabmem::set_freepointer(model, base_pfn, s.size, s.offset, obj_idx, -1)?;
    let mut chain = [0u32; crate::slab::MAX_OBJS_PER_SLAB];
    chain[0] = obj_idx;
    let mut free_state = CpuFreeState { state, cpu };
    __slab_free_with_commit(
        &mut free_state,
        model,
        DetachedFreelist {
            cache_id,
            base_pfn,
            chain,
            chain_len: 1,
        },
        committed,
    )
}

/// Enqueue one detached sheaf through the production RCU operation.
pub fn deliver_sheaf(state: &mut SlubState, cache_id: u32, sheaf_id: u64) -> Result<(), SlabError> {
    state.rcu().call_rcu(RcuKind::Sheaf(sheaf_id, cache_id))
}

/// Enqueue one detached sheaf onto `cpu`'s RCU queue and retire the claimed
/// deferred entry under the same exclusive borrow.
pub(crate) fn deliver_queued_sheaf(
    state: &mut SlubState,
    cpu: usize,
    cache_id: u32,
    sheaf_id: u64,
) -> Result<(), SlabError> {
    state
        .rcu_for_cpu(cpu)?
        .call_rcu(RcuKind::Sheaf(sheaf_id, cache_id))?;
    state.deferred[cpu].finish_sheaf_delivery();
    Ok(())
}

fn deferred_percpu_work_fn(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cpu: usize,
) -> Result<(usize, usize), SlabError> {
    state.deferred[cpu].begin_object_batch();
    let mut object_count = 0usize;
    while let Some((_, object)) = state.deferred[cpu].take_object_for_delivery() {
        deliver_queued_object(state, model, cpu, object)?;
        object_count += 1;
    }
    let mut sheaf_count = 0usize;
    while let Some((cache_id, sheaf_id)) = state.deferred[cpu].take_sheaf_for_delivery() {
        deliver_queued_sheaf(state, cpu, cache_id, sheaf_id)?;
        sheaf_count += 1;
    }
    Ok((object_count, sheaf_count))
}

/// `kfree_nolock(object)` (slub.c:6903-6960): the NMI/IRQ-safe
/// free for `kmalloc_nolock` objects. NULL is a no-op; an
/// unknown slab (large_kmalloc, unsupported upstream) returns
/// without freeing. The `free_to_pcs(allow_spin=false)` fast
/// path is tried first; on decline the object is deferred to
/// `deferred_percpu_work_fn`. The kasan/memcg hooks are dead
/// at the pin (config-off / no-quarantine NOLOCK discipline).
pub fn kfree_nolock(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    object: u64,
) -> Result<(), SlabError> {
    if object == 0 {
        // ZERO_OR_NULL_PTR.
        return Ok(());
    }
    let base_pfn = match virt_to_slab(model, object) {
        Ok(v) => v,
        Err(SlabError::SlabNotFound(_)) => {
            // `WARN_ONCE(1, "large_kmalloc is not supported by
            //  kfree_nolock()")` + return (upstream).
            return Ok(());
        }
        Err(e) => return Err(e),
    };
    // The model's cache-match discipline (as `kmem_cache_free`).
    let rec_cache = crate::slabmem::cache_id(model, base_pfn)?;
    if rec_cache != cache_id {
        return Err(SlabError::ObjectCacheMismatch(object, cache_id, rec_cache));
    }
    if can_free_to_pcs(model, base_pfn)?
        && free_to_pcs(state, model, zonelist, cache_id, object, false)?
    {
        return Ok(());
    }
    // `__slab_free` may sleep; avoid the complexity and defer.
    defer_free(state, cache_id, object)?;
    Ok(())
}
