// SPDX-License-Identifier: GPL-2.0-only
//! Deferred reclamation with a grace-period model
//! (`call_rcu` / `synchronize_rcu`, mm/slub.c
//! `rcu_free_sheaf` :6121, `rcu_free_sheaf_nobarn` :3024,
//! `rcu_free_slab` :3548, `free_slab` :3554).
//!
//! Upstream defers the reclamation of sheaves and
//! `SLAB_TYPESAFE_BY_RCU` slabs through `call_rcu` so RCU
//! readers can still observe the old objects until a grace
//! period elapses. The queue stores slab and sheaf identities, while
//! the kernel RCU machine gates dispatch through task::poll_grace_period.
//! An entry leaves the queue only after its
//! callback succeeds: a rejected enqueue or a failed callback
//! keeps the deferred work and its ownership queued (upstream
//! neither can fail). A deferred sheaf/slab remains fully
//! present (and its objects still flushed only at callback
//! time) until `synchronize_rcu` runs.

use buddy::BuddyObjModel;

use crate::cache::SLAB_TYPESAFE_BY_RCU;
use crate::sheaf::{
    free_empty_sheaf, sheaf_flush_unused, SlabFreeState, SlubState, MAX_EMPTY_SHEAVES,
    MAX_FULL_SHEAVES, NR_POSSIBLE_CPUS, SHEAF_NONE,
};
use crate::slab::{free_slab, SlabError};
use crate::slabmem::{self, PARTIAL_NULL};

/// The deferred reclamation work: a sheaf or a slab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RcuKind {
    /// `rcu_free_sheaf`: (sheaf id, cache id).
    Sheaf(u32, u32),
    /// `rcu_free_sheaf_nobarn`: (sheaf id, cache id).
    SheafNoBarn(u32, u32),
    /// `rcu_free_slab`: (base pfn, cache id).
    Slab(u64, u32),
    /// An ordering token for `rcu_barrier`; dequeuing it completes that
    /// token without freeing a sheaf or slab.
    Barrier(u64),
}

/// The pending-callback bound (fail-loud overflow).
pub const RCU_QUEUE_CAP: usize = 32;

/// `tree.c:417 DEFAULT_RCU_BLIMIT` (non-`RCU_STRICT_GRACE_PERIOD`):
/// the boot `rdp->blimit`, the per-`rcu_do_batch` callback quantum.
pub const DEFAULT_RCU_BLIMIT: usize = rcu::DEFAULT_RCU_BLIMIT as usize;

/// `tree.c:438 rcu_divisor` (boot 7): the quantum scaling divisor of
/// `rcu_do_batch`'s `bl = rdp->blimit.max(pending >> div)`
/// (tree.c:2613-2615). Callback floods raising `rdp->blimit` are
/// softirq-pressure state the batch harness never carries.
const RCU_DIVISOR: usize = 7;

/// The deferred callback queue + grace-period generations.
///
/// Stamps count completed waits on this queue. The wait itself is
/// identified by the shared machine's wrap-safe sequence snapshot.
#[derive(Clone, Copy, Debug)]
pub struct RcuQueue {
    pending: [Option<(RcuKind, u64)>; RCU_QUEUE_CAP],
    len: usize,
    // A detached slab can arrive even when the inline FIFO is full.
    // Like slab->rcu_head, each such slab owns its own continuation.
    first: u64,
    last: u64,
    linked: usize,
    /// The number of completed grace periods.
    pub completed_gp: u64,
    /// The `rdp->n_cbs_invoked` counterpart (kernel/rcu/tree.c:2685 —
    /// the cumulative dispatched-callback count, the debugfs
    /// `rcudata` observer): every `rcu_do_batch` step adds its
    /// `count`. The flush corpus's `r` echo reads its delta across
    /// the `rcu_barrier` window.
    pub n_cbs_invoked: u64,
    /// An in-flight normal GP, retained across blocked polls.
    waiting: Option<u64>,
    /// Minimum stamp for later enqueues after a merge.  This keeps new
    /// callbacks behind migrated entries without changing completed_gp.
    not_before: u64,
}

impl RcuQueue {
    /// The empty queue (grace period 0).
    pub const fn new() -> Self {
        Self {
            pending: [None; RCU_QUEUE_CAP],
            len: 0,
            first: PARTIAL_NULL,
            last: PARTIAL_NULL,
            linked: 0,
            completed_gp: 0,
            n_cbs_invoked: 0,
            waiting: None,
            not_before: 0,
        }
    }

    /// A callback arriving after the wait started cannot share it.
    fn stamp(&self) -> u64 {
        let stamp = self
            .completed_gp
            .wrapping_add(1 + u64::from(self.waiting.is_some()));
        if self.not_before != 0 && rcu::gp::ULONG_CMP_LT(stamp, self.not_before) {
            self.not_before
        } else {
            stamp
        }
    }

    /// `call_rcu()`: defer `kind` until the grace period it stamps.
    pub fn call_rcu(&mut self, kind: RcuKind) -> Result<(), SlabError> {
        if self.pending_len() >= RCU_QUEUE_CAP {
            return Err(SlabError::RcuQueueOverflow);
        }
        let stamp = self.stamp();
        self.pending[self.len] = Some((kind, stamp));
        self.len += 1;
        Ok(())
    }

    /// Entrain an ordering token behind the last pending callback.  The token
    /// shares that callback's stamp, so it does not invent a new grace period.
    pub(crate) fn entrain_barrier(&mut self, id: u64) -> Result<(), SlabError> {
        if self.len == 0 {
            return Ok(());
        }
        if self.linked != 0 {
            return Err(SlabError::RcuMigrationLinked);
        }
        if self.len >= RCU_QUEUE_CAP {
            return Err(SlabError::RcuQueueOverflow);
        }
        let stamp = self.pending[self.len - 1].expect("dense RCU queue").1;
        self.pending[self.len] = Some((RcuKind::Barrier(id), stamp));
        self.len += 1;
        Ok(())
    }

    /// Merge an inline source queue using the pinned done/pending split.
    /// Done entries precede the destination's old entries; pending entries
    /// follow them.  The source is empty only after the complete transfer.
    pub(crate) fn merge_inline_from(
        &mut self,
        src: &mut RcuQueue,
        model: &BuddyObjModel<'_>,
    ) -> Result<(), SlabError> {
        if self.linked != 0 || src.linked != 0 {
            return Err(SlabError::RcuMigrationLinked);
        }
        if src.len == 0 {
            return Ok(());
        }
        let done = src.done_prefix(model)?;
        let total = self
            .len
            .checked_add(src.len)
            .ok_or(SlabError::RcuQueueOverflow)?;
        if total > RCU_QUEUE_CAP {
            return Err(SlabError::RcuQueueOverflow);
        }

        let mut merged = [None; RCU_QUEUE_CAP];
        let mut next = 0;
        for slot in &src.pending[..done] {
            merged[next] = *slot;
            next += 1;
        }
        for slot in &self.pending[..self.len] {
            merged[next] = *slot;
            next += 1;
        }
        for slot in &src.pending[done..src.len] {
            merged[next] = *slot;
            next += 1;
        }
        let last_stamp = merged[total - 1].expect("nonempty merged RCU queue").1;
        let next_stamp = last_stamp
            .checked_add(1)
            .ok_or(SlabError::RcuQueueOverflow)?;
        if self.not_before == 0 || rcu::gp::ULONG_CMP_LT(self.not_before, next_stamp) {
            self.not_before = next_stamp;
        }
        self.pending = merged;
        self.len = total;
        src.pending = [None; RCU_QUEUE_CAP];
        src.len = 0;
        src.not_before = 0;
        Ok(())
    }

    /// The number of deferred callbacks awaiting a grace period.
    pub fn pending_len(&self) -> usize {
        self.len + self.linked
    }

    /// Validate every slab-owned continuation before a caller can commit a
    /// free or append another link.  The bounded walk also rejects cycles,
    /// premature termination, and a tail pointer that disagrees with the chain.
    pub(crate) fn validate_continuations(
        &self,
        model: &BuddyObjModel<'_>,
    ) -> Result<(), SlabError> {
        let mut cur = self.first;
        let mut previous = PARTIAL_NULL;
        for index in 0..self.linked {
            slabmem::cache_id(model, cur)?;
            slabmem::list_prev(model, cur)?;
            let next = slabmem::list_next(model, cur)?;
            if next == cur {
                return Err(SlabError::ListCorrupt(cur));
            }
            if index + 1 == self.linked {
                if next != PARTIAL_NULL {
                    return Err(SlabError::ListCorrupt(next));
                }
            } else if next == PARTIAL_NULL {
                return Err(SlabError::ListCorrupt(cur));
            }
            previous = cur;
            cur = next;
        }
        if self.linked != 0 && (cur != PARTIAL_NULL || previous != self.last) {
            return Err(SlabError::ListCorrupt(self.last));
        }
        Ok(())
    }

    /// Validate the records that a slab-owned continuation will read or
    /// write. The caller can use this before committing any other free
    /// effects; `defer_slab` repeats the same check before its first write.
    pub(crate) fn validate_slab_defer(
        &self,
        model: &BuddyObjModel<'_>,
        pfn: u64,
    ) -> Result<(), SlabError> {
        self.validate_continuations(model)?;
        slabmem::cache_id(model, pfn)?;
        slabmem::list_next(model, pfn)?;
        slabmem::list_prev(model, pfn)?;
        let mut cur = self.first;
        for _ in 0..self.linked {
            if cur == pfn {
                return Err(SlabError::ListCorrupt(pfn));
            }
            cur = slabmem::list_next(model, cur)?;
        }
        Ok(())
    }

    fn defer_slab(
        &mut self,
        model: &mut BuddyObjModel<'_>,
        pfn: u64,
        cache: u32,
    ) -> Result<(), SlabError> {
        if self.linked == 0 && self.len < RCU_QUEUE_CAP {
            return self.call_rcu(RcuKind::Slab(pfn, cache));
        }
        // The slab is off the partial list. Its two link words now store
        // the next PFN and the awaited grace period until promoted to
        // the FIFO.  Linux call_rcu() is infallible; a full inline array
        // therefore extends the slab-owned chain instead of rejecting the
        // already-committed free or losing the callback.
        self.validate_slab_defer(model, pfn)?;
        slabmem::set_list_next(model, pfn, PARTIAL_NULL)?;
        let stamp = self.stamp();
        slabmem::set_list_prev(model, pfn, stamp)?;
        if self.linked == 0 {
            self.first = pfn;
        } else {
            slabmem::set_list_next(model, self.last, pfn)?;
        }
        self.last = pfn;
        self.linked += 1;
        Ok(())
    }

    /// The inline prefix of the queued callbacks (FIFO order, with their
    /// enqueue-generation tags) — the ownership audit view for
    /// retention checks.
    pub fn pending_slice(&self) -> &[Option<(RcuKind, u64)>] {
        &self.pending[..self.len]
    }

    /// Include the slab-owned suffix in the ownership audit.
    pub fn pending<'a>(
        &'a self,
        model: &'a BuddyObjModel<'_>,
    ) -> impl Iterator<Item = Result<(RcuKind, u64), SlabError>> + 'a {
        let mut pfn = self.first;
        self.pending_slice()
            .iter()
            .flatten()
            .copied()
            .map(Ok)
            .chain((0..self.linked).map(move |_| {
                let item = (
                    RcuKind::Slab(pfn, slabmem::cache_id(model, pfn)?),
                    slabmem::list_prev(model, pfn)?,
                );
                pfn = slabmem::list_next(model, pfn)?;
                Ok(item)
            }))
    }

    /// The prefix of queued callbacks whose stamped grace period has
    /// completed (the DONE segment `rcu_segcblist_advance` produces
    /// and `rcu_do_batch` dispatches; stamps are non-decreasing, so
    /// the first stamp beyond the completed generation ends it).
    fn done_prefix(&self, model: &BuddyObjModel<'_>) -> Result<usize, SlabError> {
        let mut n = 0;
        for slot in &self.pending[..self.len] {
            match slot {
                Some((_, stamp)) if rcu::gp::ULONG_CMP_GE(self.completed_gp, *stamp) => n += 1,
                _ => return Ok(n),
            }
        }
        let mut pfn = self.first;
        for _ in 0..self.linked {
            if rcu::gp::ULONG_CMP_LT(self.completed_gp, slabmem::list_prev(model, pfn)?) {
                break;
            }
            n += 1;
            pfn = slabmem::list_next(model, pfn)?;
        }
        Ok(n)
    }

    /// Validate the records that `pop_completed` will read before a callback
    /// can commit or the queue can be shifted. The promotion is fallible, so
    /// its preflight must precede the callback's first observable effect.
    fn validate_pop_completed(&self, model: &BuddyObjModel<'_>) -> Result<(), SlabError> {
        if self.linked != 0 {
            let pfn = self.first;
            slabmem::cache_id(model, pfn)?;
            slabmem::list_prev(model, pfn)?;
            slabmem::list_next(model, pfn)?;
        }
        Ok(())
    }

    fn pop_completed(&mut self, model: &BuddyObjModel<'_>) -> Result<(), SlabError> {
        self.pending.copy_within(1..self.len, 0);
        self.len -= 1;
        self.pending[self.len] = None;
        if self.linked != 0 {
            let pfn = self.first;
            let cache = slabmem::cache_id(model, pfn)?;
            let gp = slabmem::list_prev(model, pfn)?;
            self.first = slabmem::list_next(model, pfn)?;
            self.linked -= 1;
            if self.linked == 0 {
                self.last = PARTIAL_NULL;
            }
            self.pending[self.len] = Some((RcuKind::Slab(pfn, cache), gp));
            self.len += 1;
        }
        Ok(())
    }
}

impl Default for RcuQueue {
    fn default() -> Self {
        Self::new()
    }
}

/// `rcu_free_sheaf` (slub.c:6121): put a full sheaf to the
/// barn when it has room; otherwise flush its objects and put
/// it to the empty barn, or free the sheaf memory.
pub fn rcu_free_sheaf(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    sheaf_id: u32,
    cache_id: u32,
) -> Result<(), SlabError> {
    // `__rcu_free_sheaf_prepare`: the hooks are dead in this
    // config (slab_free_hook ≡ true, pfmemalloc false), so
    // every object survives and `pfmemalloc` is false.
    if state.sheaf_pool.get(sheaf_id)?.size == 0 {
        // `empty:` — the barn empty put or the free.
        if state.barns[cache_id as usize].allocated
            && state.barns[cache_id as usize].nr_empty() < MAX_EMPTY_SHEAVES
        {
            return state.barns[cache_id as usize].put_empty_sheaf(sheaf_id);
        }
        return free_empty_sheaf(state, model, zonelist, sheaf_id);
    }
    if state.barns[cache_id as usize].allocated
        && state.barns[cache_id as usize].nr_full() < MAX_FULL_SHEAVES
    {
        return state.barns[cache_id as usize].put_full_sheaf(sheaf_id);
    }
    // `flush:` — flush the objects, then the empty put or free.
    sheaf_flush_unused(state, model, cache_id, sheaf_id)?;
    if state.barns[cache_id as usize].allocated
        && state.barns[cache_id as usize].nr_empty() < MAX_EMPTY_SHEAVES
    {
        return state.barns[cache_id as usize].put_empty_sheaf(sheaf_id);
    }
    free_empty_sheaf(state, model, zonelist, sheaf_id)
}

/// `rcu_free_sheaf_nobarn` (slub.c:3024): flush and free,
/// never using the barn.
pub fn rcu_free_sheaf_nobarn(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    sheaf_id: u32,
    cache_id: u32,
) -> Result<(), SlabError> {
    sheaf_flush_unused(state, model, cache_id, sheaf_id)?;
    free_empty_sheaf(state, model, zonelist, sheaf_id)
}

/// `rcu_free_slab` (slub.c:3548): the deferred `__free_slab`.
pub fn rcu_free_slab<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    base_pfn: u64,
) -> Result<(), SlabError> {
    let cache = state.cache_snapshot(cache_id)?;
    free_slab(model, state.vmstat(), &cache, base_pfn)
}

/// `free_slab` (slub.c:3554): `SLAB_TYPESAFE_BY_RCU` slabs are
/// deferred through `call_rcu`; others are freed immediately.
pub fn free_slab_deferred<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    base_pfn: u64,
) -> Result<(), SlabError> {
    let flags = state.cache_snapshot(cache_id)?.flags;
    if flags & SLAB_TYPESAFE_BY_RCU != 0 {
        state.rcu().defer_slab(model, base_pfn, cache_id)
    } else {
        rcu_free_slab(state, model, cache_id, base_pfn)
    }
}

/// flush_rcu_sheaf (mm/slub.c:4130-4149). Detach under the local
/// lock and enqueue after unlocking. A rejected enqueue retains ownership.
pub fn flush_rcu_free(state: &mut SlubState, cache_id: u32) -> Result<bool, SlabError> {
    let cpu = state.current_cpu;
    state.sheaf_lock(cache_id)?;
    let slot = &mut state.cache_sheaves[cache_id as usize].percpu[cpu].rcu_free;
    let sheaf = core::mem::replace(slot, SHEAF_NONE);
    state.sheaf_unlock(cache_id)?;
    if sheaf == SHEAF_NONE {
        return Ok(false);
    }
    if let Err(e) = state.rcu().call_rcu(RcuKind::SheafNoBarn(sheaf, cache_id)) {
        state.sheaf_lock(cache_id)?;
        state.cache_sheaves[cache_id as usize].percpu[cpu].rcu_free = sheaf;
        state.sheaf_unlock(cache_id)?;
        return Err(e);
    }
    Ok(true)
}

/// `synchronize_rcu()`: advance one grace period and run the DONE
/// batch (callbacks whose stamped GP completed) in FIFO order, up to
/// the `rcu_do_batch` quantum, dispatching each kind to its upstream
/// callback. An entry is removed only after
/// its callback succeeds; entries enqueued during the dispatch
/// wait for the next grace period. On a callback failure the
/// failed entry and the unrun remainder stay queued (upstream
/// callbacks run from the infallible RCU core list — the model
/// must not discard their deferred work).
///
/// Returns the dispatched callback count — the `rcu_do_batch()`
/// return leg (tree.c `static int rcu_do_batch`, whose `count` of
/// invoked callbacks feeds `rdp->n_cbs_invoked` and the caller's
/// reschedule decision, tree.c:2684). The quantum excess stays
/// queued and is NOT counted.
pub fn synchronize_rcu(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
) -> Result<usize, SlabError> {
    dispatch_batch(state, model, zonelist, usize::MAX)
}

fn dispatch_batch(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    limit: usize,
) -> Result<usize, SlabError> {
    // An entrained barrier can drain a DONE prefix without waiting
    // through another GP. A synchronize request still needs a full GP.
    if limit == usize::MAX || state.rcu().done_prefix(model)? == 0 {
        let cpu = state.current_cpu;
        if !task::try_poll_grace_period_on_cpu(&mut state.rcu().waiting, cpu, 0)
            .map_err(SlabError::RcuCpuUnavailable)?
        {
            return Err(SlabError::RcuGracePending);
        }
        let completed_gp = state.rcu().completed_gp;
        state.rcu().completed_gp = completed_gp.wrapping_add(1);
    }
    // The rcu_do_batch quantum (tree.c:2613-2615
    // `bl = blimit.max(pending >> div)`): the quantum excess stays
    // DONE for the next pass (this op IS the scripted raise). The
    // count is snapshotted before the first callback — the
    // extraction precedes invocation, so a nested call_rcu joins a
    // later batch.
    let done = state.rcu().done_prefix(model)?;
    let quantum = DEFAULT_RCU_BLIMIT.max(done >> RCU_DIVISOR);
    let mut dispatched = 0usize;
    for _ in 0..done.min(quantum).min(limit) {
        state.rcu().validate_pop_completed(model)?;
        let (kind, _) = state.rcu().pending[0].expect("dense RCU queue");
        let ran = match kind {
            RcuKind::Sheaf(sheaf_id, cache_id) => {
                rcu_free_sheaf(state, model, zonelist, sheaf_id, cache_id)
            }
            RcuKind::SheafNoBarn(sheaf_id, cache_id) => {
                rcu_free_sheaf_nobarn(state, model, zonelist, sheaf_id, cache_id)
            }
            RcuKind::Slab(base_pfn, cache_id) => rcu_free_slab(state, model, cache_id, base_pfn),
            // The token is complete when it is dequeued after all preceding
            // callbacks; rcu_barrier does not return before that dequeue.
            RcuKind::Barrier(_) => Ok(()),
        };
        // On failure the failed callback and everything behind it
        // stay queued; the error stays loud for the next attempt.
        ran?;
        state.rcu().pop_completed(model)?;
        dispatched += 1;
        state.rcu().n_cbs_invoked += 1;
    }
    Ok(dispatched)
}

/// Migrate one offline CPU's inline callback queue to an online destination.
/// The barrier token is entrained before the done/pending merge and moves with
/// the callbacks.  Linked continuations and capacity overflow are rejected
/// before any queue is changed.
pub fn migrate_rcu_callbacks(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    outgoing: usize,
    destination: usize,
    barrier_id: u64,
) -> Result<(), SlabError> {
    if outgoing >= NR_POSSIBLE_CPUS || destination >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(outgoing.max(destination)));
    }
    if outgoing == destination {
        return Ok(());
    }
    let (src, dst) = state.rcu_pair(outgoing, destination)?;
    if src.pending_len() == 0 {
        return Ok(());
    }
    if src.linked != 0 || dst.linked != 0 {
        return Err(SlabError::RcuMigrationLinked);
    }
    let required = src
        .len
        .checked_add(1)
        .and_then(|len| len.checked_add(dst.len))
        .ok_or(SlabError::RcuQueueOverflow)?;
    if required > RCU_QUEUE_CAP {
        return Err(SlabError::RcuQueueOverflow);
    }
    // Validate the source view before entraining the token.  Inline queues
    // need no backing reads, but keep the same fallible observation point as
    // the general merge so failures cannot follow a partial transfer.
    let _ = src.done_prefix(model)?;
    src.entrain_barrier(barrier_id)?;
    if let Err(error) = dst.merge_inline_from(src, model) {
        // merge_inline_from commits only after its complete temporary array is
        // built.  Remove the just-entrained token if a later validation fails.
        if src.len != 0
            && matches!(src.pending[src.len - 1], Some((RcuKind::Barrier(id), _)) if id == barrier_id)
        {
            src.len -= 1;
            src.pending[src.len] = None;
        }
        return Err(error);
    }
    Ok(())
}

/// Drain the current CPU's queue through the FIFO position of Linux's
/// barrier callback (tree.c:3830). Enqueues by earlier callbacks land behind
/// that position.
fn rcu_barrier_on_cpu(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
) -> Result<(), SlabError> {
    let mut remaining = state.rcu().pending_len();
    while remaining != 0 {
        // A late first arrival can be stamped one GP beyond an
        // interrupted wait. Only that earlier wait may finish empty.
        let resuming = state.rcu().waiting.is_some();
        let ran = dispatch_batch(state, model, zonelist, remaining)?;
        if ran == 0 && !resuming {
            return Err(SlabError::RcuBarrierStall);
        }
        remaining -= ran;
    }
    Ok(())
}

/// `rcu_barrier()` waits for preceding callbacks on every possible CPU.
/// Each queue is dispatched in its owning CPU context; offline queue
/// migration and the kernel's `rcu_barrier_entrain` state are separate work.
pub fn rcu_barrier(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
) -> Result<(), SlabError> {
    let current = state.current_cpu;
    let destination = if current < NR_POSSIBLE_CPUS && state.cpu_online[current] {
        Some(current)
    } else {
        (0..NR_POSSIBLE_CPUS).find(|&cpu| state.cpu_online[cpu])
    };
    let Some(destination) = destination else {
        return Err(SlabError::RcuBarrierStall);
    };

    // Reject known migration failures before changing any queue.  Offline
    // queues are then entrained and merged into the selected online CPU.
    let mut required = state.rcu_for_cpu_ref(destination)?.pending_len();
    for cpu in 0..NR_POSSIBLE_CPUS {
        if state.cpu_online[cpu] || state.rcu_for_cpu_ref(cpu)?.pending_len() == 0 {
            continue;
        }
        let (src, dst) = state.rcu_pair(cpu, destination)?;
        if src.linked != 0 || dst.linked != 0 {
            return Err(SlabError::RcuMigrationLinked);
        }
        let additional = src
            .pending_len()
            .checked_add(1)
            .ok_or(SlabError::RcuQueueOverflow)?;
        required = required
            .checked_add(additional)
            .ok_or(SlabError::RcuQueueOverflow)?;
        if required > RCU_QUEUE_CAP {
            return Err(SlabError::RcuQueueOverflow);
        }
        let _ = src.done_prefix(model)?;
    }
    let barrier_id = state
        .next_rcu_barrier_id
        .checked_add(1)
        .ok_or(SlabError::RcuQueueOverflow)?;
    state.next_rcu_barrier_id = barrier_id;
    for cpu in 0..NR_POSSIBLE_CPUS {
        if !state.cpu_online[cpu] && state.rcu_for_cpu_ref(cpu)?.pending_len() != 0 {
            migrate_rcu_callbacks(state, model, cpu, destination, barrier_id)?;
        }
    }
    for cpu in 0..NR_POSSIBLE_CPUS {
        state.with_cpu(cpu, |state| rcu_barrier_on_cpu(state, model, zonelist))?;
    }
    Ok(())
}
