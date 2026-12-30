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

/// Indexed storage for barrier heads which cannot fit in the inline FIFO.
/// The bound is a model resource bound, not a Linux callback-list bound;
/// exhaustion is reported before migration rather than losing a token.
pub const RCU_BARRIER_CAP: usize = NR_POSSIBLE_CPUS * RCU_QUEUE_CAP;

const RCU_NODE_TAG_MASK: u64 = (1u64 << 62) | (1u64 << 63);
const RCU_NODE_BARRIER_TAG: u64 = 1u64 << 63;

fn barrier_node_handle(index: usize) -> u64 {
    RCU_NODE_BARRIER_TAG | index as u64
}

fn barrier_node_index(handle: u64) -> Option<usize> {
    if handle & RCU_NODE_TAG_MASK != RCU_NODE_BARRIER_TAG {
        return None;
    }
    let index = (handle & !RCU_NODE_TAG_MASK) as usize;
    (index < RCU_BARRIER_CAP).then_some(index)
}

/// A barrier head which is linked outside the inline FIFO.  The index is a
/// safe handle, not a raw pointer; the owning `SlubState` keeps the record at
/// a stable address for the whole queue operation.
#[derive(Clone, Copy, Debug)]
pub struct RcuBarrierNode {
    pub id: u64,
    pub stamp: u64,
    pub next: u64,
    pub in_use: bool,
}

impl RcuBarrierNode {
    pub const fn new() -> Self {
        Self {
            id: 0,
            stamp: 0,
            next: PARTIAL_NULL,
            in_use: false,
        }
    }
}

impl Default for RcuBarrierNode {
    fn default() -> Self {
        Self::new()
    }
}

/// Read-only callback-node context.  Slab links stay in the pinned slab
/// records; barrier links stay in the indexed records above.
#[derive(Clone, Copy)]
pub struct RcuContext<'a, 'm> {
    model: &'a BuddyObjModel<'m>,
    barriers: Option<&'a [RcuBarrierNode; RCU_BARRIER_CAP]>,
}

impl<'a, 'm> RcuContext<'a, 'm> {
    pub fn new(
        model: &'a BuddyObjModel<'m>,
        barriers: &'a [RcuBarrierNode; RCU_BARRIER_CAP],
    ) -> Self {
        Self {
            model,
            barriers: Some(barriers),
        }
    }

    pub(crate) fn slab_only(model: &'a BuddyObjModel<'m>) -> Self {
        Self {
            model,
            barriers: None,
        }
    }
}

/// Mutable callback-node context used by transfer and deferral operations.
pub struct RcuContextMut<'a, 'm> {
    model: &'a mut BuddyObjModel<'m>,
    barriers: Option<&'a mut [RcuBarrierNode; RCU_BARRIER_CAP]>,
}

impl<'a, 'm> RcuContextMut<'a, 'm> {
    pub(crate) fn new(
        model: &'a mut BuddyObjModel<'m>,
        barriers: &'a mut [RcuBarrierNode; RCU_BARRIER_CAP],
    ) -> Self {
        Self {
            model,
            barriers: Some(barriers),
        }
    }

    fn slab_only(model: &'a mut BuddyObjModel<'m>) -> Self {
        Self {
            model,
            barriers: None,
        }
    }

    fn read(&self) -> RcuContext<'_, '_> {
        RcuContext {
            model: &*self.model,
            barriers: self.barriers.as_deref(),
        }
    }
}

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

#[derive(Clone, Copy, Debug)]
struct RcuNodeRef {
    kind: RcuKind,
    stamp: u64,
    next: u64,
    barrier: Option<usize>,
}

struct RcuPendingIter<'a, 'b, 'm> {
    queue: &'a RcuQueue,
    context: RcuContext<'b, 'm>,
    inline: usize,
    node: u64,
    remaining: usize,
}

impl Iterator for RcuPendingIter<'_, '_, '_> {
    type Item = Result<(RcuKind, u64), SlabError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.inline < self.queue.len {
            let item = self.queue.pending[self.inline].expect("dense RCU queue");
            self.inline += 1;
            return Some(Ok(item));
        }
        if self.remaining == 0 {
            return None;
        }
        match self.queue.read_node(self.node, &self.context) {
            Ok(node) => {
                self.node = node.next;
                self.remaining -= 1;
                Some(Ok((node.kind, node.stamp)))
            }
            Err(error) => {
                self.remaining = 0;
                Some(Err(error))
            }
        }
    }
}

impl RcuQueue {
    fn read_node(
        &self,
        handle: u64,
        context: &RcuContext<'_, '_>,
    ) -> Result<RcuNodeRef, SlabError> {
        if handle == PARTIAL_NULL {
            return Err(SlabError::ListCorrupt(handle));
        }
        if handle & RCU_NODE_TAG_MASK == 0 {
            let cache = slabmem::cache_id(context.model, handle)?;
            let stamp = slabmem::list_prev(context.model, handle)?;
            let next = slabmem::list_next(context.model, handle)?;
            return Ok(RcuNodeRef {
                kind: RcuKind::Slab(handle, cache),
                stamp,
                next,
                barrier: None,
            });
        }
        let index = barrier_node_index(handle).ok_or(SlabError::ListCorrupt(handle))?;
        let barriers = context.barriers.ok_or(SlabError::RcuMigrationLinked)?;
        let node = barriers.get(index).ok_or(SlabError::ListCorrupt(handle))?;
        if !node.in_use {
            return Err(SlabError::ListCorrupt(handle));
        }
        Ok(RcuNodeRef {
            kind: RcuKind::Barrier(node.id),
            stamp: node.stamp,
            next: node.next,
            barrier: Some(index),
        })
    }

    fn write_node_next(
        handle: u64,
        next: u64,
        context: &mut RcuContextMut<'_, '_>,
    ) -> Result<(), SlabError> {
        if handle & RCU_NODE_TAG_MASK == 0 {
            return slabmem::set_list_next(context.model, handle, next);
        }
        let index = barrier_node_index(handle).ok_or(SlabError::ListCorrupt(handle))?;
        let barriers = context
            .barriers
            .as_deref_mut()
            .ok_or(SlabError::RcuQueueOverflow)?;
        let node = barriers
            .get_mut(index)
            .ok_or(SlabError::ListCorrupt(handle))?;
        if !node.in_use {
            return Err(SlabError::ListCorrupt(handle));
        }
        node.next = next;
        Ok(())
    }

    fn write_node_stamp(
        handle: u64,
        stamp: u64,
        context: &mut RcuContextMut<'_, '_>,
    ) -> Result<(), SlabError> {
        if handle & RCU_NODE_TAG_MASK == 0 {
            return slabmem::set_list_prev(context.model, handle, stamp);
        }
        let index = barrier_node_index(handle).ok_or(SlabError::ListCorrupt(handle))?;
        let barriers = context
            .barriers
            .as_deref_mut()
            .ok_or(SlabError::RcuQueueOverflow)?;
        let node = barriers
            .get_mut(index)
            .ok_or(SlabError::ListCorrupt(handle))?;
        if !node.in_use {
            return Err(SlabError::ListCorrupt(handle));
        }
        node.stamp = stamp;
        Ok(())
    }

    fn allocate_barrier(
        id: u64,
        stamp: u64,
        context: &mut RcuContextMut<'_, '_>,
    ) -> Result<u64, SlabError> {
        let barriers = context
            .barriers
            .as_deref_mut()
            .ok_or(SlabError::RcuQueueOverflow)?;
        let index = barriers
            .iter()
            .position(|node| !node.in_use)
            .ok_or(SlabError::RcuQueueOverflow)?;
        barriers[index] = RcuBarrierNode {
            id,
            stamp,
            next: PARTIAL_NULL,
            in_use: true,
        };
        Ok(barrier_node_handle(index))
    }

    fn release_barrier(index: usize, context: &mut RcuContextMut<'_, '_>) {
        if let Some(barriers) = context.barriers.as_deref_mut() {
            if let Some(node) = barriers.get_mut(index) {
                *node = RcuBarrierNode::new();
            }
        }
    }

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

    /// `call_rcu()`: defer `kind` until the grace period it stamps.  The
    /// context-free form retains the original bounded inline behavior.  A
    /// linked queue is never silently reordered by appending an inline item.
    pub fn call_rcu(&mut self, kind: RcuKind) -> Result<(), SlabError> {
        if self.linked != 0 || self.len >= RCU_QUEUE_CAP {
            return Err(SlabError::RcuQueueOverflow);
        }
        let stamp = self.stamp();
        self.pending[self.len] = Some((kind, stamp));
        self.len += 1;
        Ok(())
    }

    fn last_stamp(&self, context: &RcuContext<'_, '_>) -> Result<u64, SlabError> {
        if self.linked != 0 {
            return Ok(self.read_node(self.last, context)?.stamp);
        }
        self.pending[self.len - 1]
            .map(|entry| entry.1)
            .ok_or(SlabError::ListCorrupt(PARTIAL_NULL))
    }

    fn append_handle(
        &mut self,
        handle: u64,
        stamp: u64,
        context: &mut RcuContextMut<'_, '_>,
    ) -> Result<(), SlabError> {
        let old = self.read_node(handle, &context.read())?;
        Self::write_node_stamp(handle, stamp, context)?;
        if let Err(error) = Self::write_node_next(handle, PARTIAL_NULL, context) {
            Self::write_node_stamp(handle, old.stamp, context)?;
            return Err(error);
        }
        if self.linked != 0 {
            if let Err(error) = Self::write_node_next(self.last, handle, context) {
                Self::write_node_next(handle, old.next, context)?;
                Self::write_node_stamp(handle, old.stamp, context)?;
                return Err(error);
            }
        }
        if self.linked == 0 {
            self.first = handle;
        }
        self.last = handle;
        self.linked += 1;
        Ok(())
    }

    /// Append one callback without changing its awaited generation.  This is
    /// used by migration, where the stamp belongs to the original enqueue.
    fn push_back_ctx(
        &mut self,
        kind: RcuKind,
        stamp: u64,
        context: &mut RcuContextMut<'_, '_>,
    ) -> Result<(), SlabError> {
        if self.linked == 0 && self.len < RCU_QUEUE_CAP {
            self.pending[self.len] = Some((kind, stamp));
            self.len += 1;
            return Ok(());
        }
        match kind {
            RcuKind::Slab(pfn, cache) => {
                self.validate_slab_defer_ctx(pfn, &context.read())?;
                let actual_cache = slabmem::cache_id(context.model, pfn)?;
                if actual_cache != cache {
                    return Err(SlabError::ObjectCacheMismatch(pfn, cache, actual_cache));
                }
                self.append_handle(pfn, stamp, context)
            }
            RcuKind::Barrier(id) => {
                let handle = Self::allocate_barrier(id, stamp, context)?;
                if let Err(error) = self.append_handle(handle, stamp, context) {
                    if let Some(index) = barrier_node_index(handle) {
                        Self::release_barrier(index, context);
                    }
                    return Err(error);
                }
                Ok(())
            }
            RcuKind::Sheaf(_, _) | RcuKind::SheafNoBarn(_, _) => {
                // Sheaf callbacks retain the original inline ownership rule;
                // never put one ahead of an existing linked suffix.
                Err(SlabError::RcuQueueOverflow)
            }
        }
    }

    /// Entrain an ordering token behind the last pending callback.  Inline
    /// queues keep their original representation; a linked or full queue gets
    /// an indexed barrier node so the token remains behind every callback.
    pub(crate) fn entrain_barrier_ctx(
        &mut self,
        id: u64,
        context: &mut RcuContextMut<'_, '_>,
    ) -> Result<(), SlabError> {
        if self.pending_len() == 0 {
            return Ok(());
        }
        self.validate_continuations_ctx(&context.read())?;
        let stamp = self.last_stamp(&context.read())?;
        if self.linked == 0 && self.len < RCU_QUEUE_CAP {
            self.pending[self.len] = Some((RcuKind::Barrier(id), stamp));
            self.len += 1;
            return Ok(());
        }
        let handle = Self::allocate_barrier(id, stamp, context)?;
        if let Err(error) = self.append_handle(handle, stamp, context) {
            if let Some(index) = barrier_node_index(handle) {
                Self::release_barrier(index, context);
            }
            return Err(error);
        }
        Ok(())
    }

    /// The number of deferred callbacks awaiting a grace period.
    pub fn pending_len(&self) -> usize {
        self.len + self.linked
    }

    /// Validate every linked continuation before a caller can commit a free
    /// or append another link.  The bounded walk also rejects cycles,
    /// premature termination, and a tail pointer that disagrees with the chain.
    fn validate_continuations_ctx(&self, context: &RcuContext<'_, '_>) -> Result<(), SlabError> {
        if self.linked == 0 {
            return if self.first == PARTIAL_NULL && self.last == PARTIAL_NULL {
                Ok(())
            } else {
                Err(SlabError::ListCorrupt(self.last))
            };
        }
        let mut cur = self.first;
        let mut previous = PARTIAL_NULL;
        for index in 0..self.linked {
            let node = self.read_node(cur, context)?;
            let next = node.next;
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
        if cur != PARTIAL_NULL || previous != self.last {
            return Err(SlabError::ListCorrupt(self.last));
        }
        Ok(())
    }

    /// Validate the records that a slab-owned continuation will read or
    /// write. The caller can use this before committing any other free
    /// effects; `defer_slab` repeats the same check before its first write.
    pub(crate) fn validate_slab_defer_ctx(
        &self,
        pfn: u64,
        context: &RcuContext<'_, '_>,
    ) -> Result<(), SlabError> {
        self.validate_continuations_ctx(context)?;
        slabmem::cache_id(context.model, pfn)?;
        slabmem::list_next(context.model, pfn)?;
        slabmem::list_prev(context.model, pfn)?;
        let mut cur = self.first;
        for _ in 0..self.linked {
            if cur == pfn {
                return Err(SlabError::ListCorrupt(pfn));
            }
            cur = self.read_node(cur, context)?.next;
        }
        Ok(())
    }

    pub(crate) fn defer_slab(
        &mut self,
        model: &mut BuddyObjModel<'_>,
        pfn: u64,
        cache: u32,
    ) -> Result<(), SlabError> {
        self.defer_slab_ctx(pfn, cache, &mut RcuContextMut::slab_only(model))
    }

    pub(crate) fn defer_slab_ctx(
        &mut self,
        pfn: u64,
        cache: u32,
        context: &mut RcuContextMut<'_, '_>,
    ) -> Result<(), SlabError> {
        if self.linked == 0 && self.len < RCU_QUEUE_CAP {
            return self.call_rcu(RcuKind::Slab(pfn, cache));
        }
        // The slab is off the partial list. Its two link words now store
        // the next handle and the awaited grace period until promoted to
        // the FIFO.  Linux call_rcu() is infallible; a full inline array
        // therefore extends the linked chain instead of losing the callback.
        self.validate_slab_defer_ctx(pfn, &context.read())?;
        let actual_cache = slabmem::cache_id(context.model, pfn)?;
        if actual_cache != cache {
            return Err(SlabError::ObjectCacheMismatch(pfn, cache, actual_cache));
        }
        let stamp = self.stamp();
        self.append_handle(pfn, stamp, context)
    }

    /// The inline prefix of the queued callbacks (FIFO order, with their
    /// enqueue-generation tags) — the ownership audit view for
    /// retention checks.
    pub fn pending_slice(&self) -> &[Option<(RcuKind, u64)>] {
        &self.pending[..self.len]
    }

    /// Include linked callbacks in the ownership audit.  The slab-only
    /// compatibility view rejects an indexed barrier rather than inventing
    /// its identity; production callers provide the barrier records.
    pub fn pending<'a>(
        &'a self,
        model: &'a BuddyObjModel<'_>,
    ) -> impl Iterator<Item = Result<(RcuKind, u64), SlabError>> + 'a {
        self.pending_with_context(RcuContext::slab_only(model))
    }

    pub fn pending_with_context<'a, 'm>(
        &'a self,
        context: RcuContext<'a, 'm>,
    ) -> impl Iterator<Item = Result<(RcuKind, u64), SlabError>> + 'a
    where
        'm: 'a,
    {
        RcuPendingIter {
            queue: self,
            context,
            inline: 0,
            node: self.first,
            remaining: self.linked,
        }
    }

    /// The prefix of queued callbacks whose stamped grace period has
    /// completed (the DONE segment `rcu_segcblist_advance` produces
    /// and `rcu_do_batch` dispatches; stamps are non-decreasing, so
    /// the first stamp beyond the completed generation ends it).
    fn done_prefix_ctx(&self, context: &RcuContext<'_, '_>) -> Result<usize, SlabError> {
        let mut n = 0;
        for slot in &self.pending[..self.len] {
            match slot {
                Some((_, stamp)) if rcu::gp::ULONG_CMP_GE(self.completed_gp, *stamp) => n += 1,
                _ => return Ok(n),
            }
        }
        let mut cur = self.first;
        for _ in 0..self.linked {
            let node = self.read_node(cur, context)?;
            if rcu::gp::ULONG_CMP_LT(self.completed_gp, node.stamp) {
                break;
            }
            n += 1;
            cur = node.next;
        }
        Ok(n)
    }

    /// Validate the records that `pop_completed` will read before a callback
    /// can commit or the queue can be shifted. The promotion is fallible, so
    /// its preflight must precede the callback's first observable effect.
    fn validate_pop_completed_ctx(&self, context: &RcuContext<'_, '_>) -> Result<(), SlabError> {
        if self.linked != 0 {
            let first = self.read_node(self.first, context)?;
            if self.len == 0 && self.linked > 1 {
                self.read_node(first.next, context)?;
            }
        }
        Ok(())
    }

    fn promote_first_linked(
        &mut self,
        context: &mut RcuContextMut<'_, '_>,
    ) -> Result<(), SlabError> {
        if self.linked == 0 {
            return Ok(());
        }
        let node = self.read_node(self.first, &context.read())?;
        if self.len >= RCU_QUEUE_CAP {
            return Err(SlabError::RcuQueueOverflow);
        }
        self.first = node.next;
        self.linked -= 1;
        if self.linked == 0 {
            self.last = PARTIAL_NULL;
        }
        if let Some(index) = node.barrier {
            Self::release_barrier(index, context);
        }
        self.pending[self.len] = Some((node.kind, node.stamp));
        self.len += 1;
        Ok(())
    }

    /// Remove the oldest callback without invoking it.  Migration uses this
    /// to transfer complete callbacks while retaining their original stamps.
    fn pop_front_ctx(
        &mut self,
        context: &mut RcuContextMut<'_, '_>,
    ) -> Result<Option<(RcuKind, u64)>, SlabError> {
        if self.pending_len() == 0 {
            return Ok(None);
        }
        if self.len != 0 {
            // Preflight the promotion before shifting the inline prefix.
            if self.linked != 0 {
                self.read_node(self.first, &context.read())?;
            }
            let item = self.pending[0].expect("dense RCU queue");
            self.pending.copy_within(1..self.len, 0);
            self.len -= 1;
            self.pending[self.len] = None;
            self.promote_first_linked(context)?;
            return Ok(Some(item));
        }

        // With no inline prefix, remove the first linked callback and promote
        // its successor, if any, into the inline prefix.  Read both before
        // mutation so a bad successor cannot leave a half-transfer.
        let first = self.read_node(self.first, &context.read())?;
        if self.linked > 1 {
            self.read_node(first.next, &context.read())?;
        }
        self.first = first.next;
        self.linked -= 1;
        if self.linked == 0 {
            self.last = PARTIAL_NULL;
        }
        if let Some(index) = first.barrier {
            Self::release_barrier(index, context);
        }
        self.promote_first_linked(context)?;
        Ok(Some((first.kind, first.stamp)))
    }

    fn pop_completed_ctx(&mut self, context: &mut RcuContextMut<'_, '_>) -> Result<(), SlabError> {
        self.pop_front_ctx(context).map(|_| ())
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
        state.defer_slab_rcu(model, base_pfn, cache_id)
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

pub(crate) fn validate_continuations_for_state(
    state: &mut SlubState,
    model: &BuddyObjModel<'_>,
) -> Result<(), SlabError> {
    let cpu = state.current_cpu;
    let (queue, barriers) = state.rcu_and_barriers(cpu)?;
    let context = RcuContext::new(model, barriers);
    queue.validate_continuations_ctx(&context)
}

pub(crate) fn validate_slab_defer_for_state(
    state: &mut SlubState,
    model: &BuddyObjModel<'_>,
    pfn: u64,
) -> Result<(), SlabError> {
    let cpu = state.current_cpu;
    let (queue, barriers) = state.rcu_and_barriers(cpu)?;
    let context = RcuContext::new(model, barriers);
    queue.validate_slab_defer_ctx(pfn, &context)
}

fn queue_done_prefix(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
) -> Result<usize, SlabError> {
    let cpu = state.current_cpu;
    let (queue, barriers) = state.rcu_and_barriers(cpu)?;
    let context = RcuContextMut::new(model, barriers);
    queue.done_prefix_ctx(&context.read())
}

fn queue_validate_pop_completed(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
) -> Result<(), SlabError> {
    let cpu = state.current_cpu;
    let (queue, barriers) = state.rcu_and_barriers(cpu)?;
    let context = RcuContextMut::new(model, barriers);
    queue.validate_pop_completed_ctx(&context.read())
}

fn queue_front_kind(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
) -> Result<RcuKind, SlabError> {
    let cpu = state.current_cpu;
    let (queue, barriers) = state.rcu_and_barriers(cpu)?;
    let context = RcuContextMut::new(model, barriers);
    if queue.len != 0 {
        return Ok(queue.pending[0].expect("dense RCU queue").0);
    }
    Ok(queue.read_node(queue.first, &context.read())?.kind)
}

fn queue_pop_completed(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
) -> Result<(), SlabError> {
    let cpu = state.current_cpu;
    let (queue, barriers) = state.rcu_and_barriers(cpu)?;
    queue.pop_completed_ctx(&mut RcuContextMut::new(model, barriers))
}

fn dispatch_batch(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    limit: usize,
) -> Result<usize, SlabError> {
    // An entrained barrier can drain a DONE prefix without waiting
    // through another GP. A synchronize request still needs a full GP.
    if limit == usize::MAX || queue_done_prefix(state, model)? == 0 {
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
    let done = queue_done_prefix(state, model)?;
    let quantum = DEFAULT_RCU_BLIMIT.max(done >> RCU_DIVISOR);
    let mut dispatched = 0usize;
    for _ in 0..done.min(quantum).min(limit) {
        queue_validate_pop_completed(state, model)?;
        let kind = queue_front_kind(state, model)?;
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
        queue_pop_completed(state, model)?;
        dispatched += 1;
        state.rcu().n_cbs_invoked += 1;
    }
    Ok(dispatched)
}

fn check_transfer_sequence(
    sequence: impl Iterator<Item = Result<(RcuKind, u64), SlabError>>,
) -> Result<Option<u64>, SlabError> {
    let mut last_stamp = None;
    for (index, item) in sequence.enumerate() {
        let (kind, stamp) = item?;
        if index >= RCU_QUEUE_CAP
            && matches!(kind, RcuKind::Sheaf(_, _) | RcuKind::SheafNoBarn(_, _))
        {
            return Err(SlabError::RcuQueueOverflow);
        }
        last_stamp = Some(stamp);
    }
    Ok(last_stamp)
}

fn validate_inline_slabs(queue: &RcuQueue, context: &RcuContext<'_, '_>) -> Result<(), SlabError> {
    for slot in &queue.pending[..queue.len] {
        if let Some((RcuKind::Slab(pfn, cache), _)) = slot {
            let actual = slabmem::cache_id(context.model, *pfn)?;
            if actual != *cache {
                return Err(SlabError::ObjectCacheMismatch(*pfn, *cache, actual));
            }
            slabmem::list_next(context.model, *pfn)?;
            slabmem::list_prev(context.model, *pfn)?;
        }
    }
    Ok(())
}

fn count_barriers(queue: &RcuQueue, context: &RcuContext<'_, '_>) -> Result<usize, SlabError> {
    let mut count = queue.pending[..queue.len]
        .iter()
        .flatten()
        .filter(|(kind, _)| matches!(kind, RcuKind::Barrier(_)))
        .count();
    let mut cur = queue.first;
    for _ in 0..queue.linked {
        let node = queue.read_node(cur, context)?;
        count += usize::from(matches!(node.kind, RcuKind::Barrier(_)));
        cur = node.next;
    }
    Ok(count)
}

fn slab_identity(kind: RcuKind) -> Option<u64> {
    match kind {
        RcuKind::Slab(pfn, _) => Some(pfn),
        _ => None,
    }
}

/// Reject duplicate slab ownership before any transfer.  Sheaf IDs retain
/// the existing model's permissive fixture behavior; slab PFNs are unique
/// owning objects and a duplicate would make a later double free possible.
fn validate_distinct_slabs(state: &SlubState, model: &BuddyObjModel<'_>) -> Result<(), SlabError> {
    let context = RcuContext::new(model, &state.rcu_barriers);
    for first_cpu in 0..NR_POSSIBLE_CPUS {
        let first_queue = state.rcu_for_cpu_ref(first_cpu)?;
        for (first_index, first) in first_queue.pending_with_context(context).enumerate() {
            let first = first?;
            let Some(pfn) = slab_identity(first.0) else {
                continue;
            };
            for second_cpu in first_cpu..NR_POSSIBLE_CPUS {
                let second_queue = state.rcu_for_cpu_ref(second_cpu)?;
                for (second_index, second) in second_queue.pending_with_context(context).enumerate()
                {
                    if first_cpu == second_cpu && second_index <= first_index {
                        continue;
                    }
                    let second = second?;
                    if slab_identity(second.0) == Some(pfn) {
                        return Err(SlabError::ListCorrupt(pfn));
                    }
                }
            }
        }
    }
    Ok(())
}

impl RcuQueue {
    fn remove_entrained_barrier(
        &mut self,
        id: u64,
        context: &mut RcuContextMut<'_, '_>,
    ) -> Result<(), SlabError> {
        if self.linked == 0 {
            if self.len == 0
                || !matches!(self.pending[self.len - 1], Some((RcuKind::Barrier(token), _)) if token == id)
            {
                return Err(SlabError::ListCorrupt(self.last));
            }
            self.len -= 1;
            self.pending[self.len] = None;
            return Ok(());
        }
        let mut cur = self.first;
        let mut previous = PARTIAL_NULL;
        for _ in 1..self.linked {
            previous = cur;
            cur = self.read_node(cur, &context.read())?.next;
        }
        let node = self.read_node(cur, &context.read())?;
        if node.next != PARTIAL_NULL
            || cur != self.last
            || !matches!(node.kind, RcuKind::Barrier(token) if token == id)
        {
            return Err(SlabError::ListCorrupt(cur));
        }
        if previous == PARTIAL_NULL {
            self.first = PARTIAL_NULL;
        } else {
            Self::write_node_next(previous, PARTIAL_NULL, context)?;
        }
        self.last = previous;
        self.linked -= 1;
        if let Some(index) = node.barrier {
            Self::release_barrier(index, context);
        }
        Ok(())
    }
}

/// Migrate one offline CPU's callback queue to an online destination.  The
/// barrier token is entrained before the done/pending split.  Two private
/// scratch FIFOs make the pinned order explicit: source-done, old destination,
/// then source-pending.  Every fallible observation and representation check
/// precedes the transfer; the token is removed again on preflight failure.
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
    if state.rcu_for_cpu_ref(outgoing)?.pending_len() == 0 {
        return Ok(());
    }
    validate_distinct_slabs(state, model)?;
    let (src, dst, barriers) = state.rcu_pair_and_barriers(outgoing, destination)?;
    let mut context = RcuContextMut::new(model, barriers);
    src.entrain_barrier_ctx(barrier_id, &mut context)?;

    let preflight = (|| {
        let read = context.read();
        src.validate_continuations_ctx(&read)?;
        dst.validate_continuations_ctx(&read)?;
        let done = src.done_prefix_ctx(&read)?;
        let src_has_pending = done < src.pending_len();
        // These are the three private/final FIFO shapes used below.  A
        // sheaf beyond the inline bound would be reordered, so reject it
        // before changing any queue; slab and barrier links are lossless.
        let _ = check_transfer_sequence(src.pending_with_context(read).take(done))?;
        let dst_old_last = check_transfer_sequence(dst.pending_with_context(read))?;
        let _ = check_transfer_sequence(
            src.pending_with_context(read)
                .take(done)
                .chain(dst.pending_with_context(read))
                .chain(src.pending_with_context(read).skip(done)),
        )?
        .ok_or(SlabError::ListCorrupt(PARTIAL_NULL))?;
        // Translate migrated stamps into destination's per-CPU GP coordinate
        // space (kernel/rcu/rcu_segcblist.c:607-638: done callbacks join
        // destination's done segment; pending callbacks start over on
        // destination and wait for a fresh grace period there).
        let done_stamp = dst.completed_gp;
        let pend_stamp = if src_has_pending {
            let mut stamp = dst
                .completed_gp
                .checked_add(1 + u64::from(dst.waiting.is_some()))
                .ok_or(SlabError::RcuQueueOverflow)?;
            if dst.not_before != 0 && rcu::gp::ULONG_CMP_LT(stamp, dst.not_before) {
                stamp = dst.not_before;
            }
            if let Some(old_last) = dst_old_last {
                if rcu::gp::ULONG_CMP_LT(stamp, old_last) {
                    stamp = old_last;
                }
            }
            stamp
        } else {
            done_stamp
        };
        let final_last = if src_has_pending {
            pend_stamp
        } else {
            dst_old_last.unwrap_or(done_stamp)
        };
        let next_stamp = final_last
            .checked_add(1)
            .ok_or(SlabError::RcuQueueOverflow)?;
        validate_inline_slabs(src, &read)?;
        validate_inline_slabs(dst, &read)?;
        let barriers = count_barriers(src, &read)?
            .checked_add(count_barriers(dst, &read)?)
            .ok_or(SlabError::RcuQueueOverflow)?;
        if barriers > RCU_BARRIER_CAP {
            return Err(SlabError::RcuQueueOverflow);
        }
        Ok::<(usize, u64, u64, u64), SlabError>((done, done_stamp, pend_stamp, next_stamp))
    })();
    let (done_count, done_stamp, pend_stamp, next_stamp) = match preflight {
        Ok(preflight) => preflight,
        Err(error) => {
            let rollback = src.remove_entrained_barrier(barrier_id, &mut context);
            return match rollback {
                Ok(()) => Err(error),
                Err(rollback_error) => Err(rollback_error),
            };
        }
    };

    // The complete preflight above makes these transfers infallible.  Keep
    // the assertions explicit: a violated invariant must not become a silent
    // partial migration or a dropped callback.
    let mut done_queue = RcuQueue::new();
    let mut old_queue = RcuQueue::new();
    for _ in 0..done_count {
        let (kind, _) = src
            .pop_front_ctx(&mut context)
            .expect("preflighted source pop")
            .expect("preflighted source callback");
        done_queue
            .push_back_ctx(kind, done_stamp, &mut context)
            .expect("preflighted done scratch append");
    }
    while dst.pending_len() != 0 {
        let (kind, stamp) = dst
            .pop_front_ctx(&mut context)
            .expect("preflighted destination pop")
            .expect("preflighted destination callback");
        old_queue
            .push_back_ctx(kind, stamp, &mut context)
            .expect("preflighted old scratch append");
    }
    while done_queue.pending_len() != 0 {
        let (kind, stamp) = done_queue
            .pop_front_ctx(&mut context)
            .expect("preflighted done scratch pop")
            .expect("preflighted done callback");
        dst.push_back_ctx(kind, stamp, &mut context)
            .expect("preflighted destination append");
    }
    while old_queue.pending_len() != 0 {
        let (kind, stamp) = old_queue
            .pop_front_ctx(&mut context)
            .expect("preflighted old scratch pop")
            .expect("preflighted old callback");
        dst.push_back_ctx(kind, stamp, &mut context)
            .expect("preflighted destination append");
    }
    while src.pending_len() != 0 {
        let (kind, _) = src
            .pop_front_ctx(&mut context)
            .expect("preflighted source pop")
            .expect("preflighted source callback");
        dst.push_back_ctx(kind, pend_stamp, &mut context)
            .expect("preflighted destination append");
    }

    if dst.not_before == 0 || rcu::gp::ULONG_CMP_LT(dst.not_before, next_stamp) {
        dst.not_before = next_stamp;
    }
    src.not_before = 0;
    Ok(())
}

const BARRIER_PLAN_CAP: usize = 1 + 3 * NR_POSSIBLE_CPUS;

#[derive(Clone, Copy)]
struct BarrierPlanLeaf {
    cpu: usize,
    start: usize,
    len: usize,
    token: Option<(RcuKind, u64)>,
}

#[derive(Clone, Copy)]
enum BarrierPlanNode {
    Empty,
    Leaf(BarrierPlanLeaf),
    Concat(usize, usize, usize),
}

struct BarrierPlanReader<'a, 'm> {
    state: &'a SlubState,
    model: &'a BuddyObjModel<'m>,
}

impl BarrierPlanReader<'_, '_> {
    fn leaf_items(
        &self,
        leaf: BarrierPlanLeaf,
    ) -> impl Iterator<Item = Result<(RcuKind, u64), SlabError>> + '_ {
        let queue = self
            .state
            .rcu_for_cpu_ref(leaf.cpu)
            .expect("barrier plan CPU");
        let context = RcuContext::new(self.model, &self.state.rcu_barriers);
        queue
            .pending_with_context(context)
            .skip(leaf.start)
            .take(leaf.len)
            .chain(leaf.token.into_iter().map(Ok))
    }
}

fn visit_barrier_plan(
    plan: &[BarrierPlanNode; BARRIER_PLAN_CAP],
    node: usize,
    reader: &BarrierPlanReader<'_, '_>,
    visit: &mut dyn FnMut(Result<(RcuKind, u64), SlabError>) -> Result<(), SlabError>,
) -> Result<(), SlabError> {
    match plan[node] {
        BarrierPlanNode::Empty => Err(SlabError::ListCorrupt(PARTIAL_NULL)),
        BarrierPlanNode::Leaf(leaf) => {
            for item in reader.leaf_items(leaf) {
                visit(item)?;
            }
            Ok(())
        }
        BarrierPlanNode::Concat(left, middle, right) => {
            visit_barrier_plan(plan, left, reader, visit)?;
            visit_barrier_plan(plan, middle, reader, visit)?;
            visit_barrier_plan(plan, right, reader, visit)
        }
    }
}

fn check_barrier_plan(
    plan: &[BarrierPlanNode; BARRIER_PLAN_CAP],
    root: usize,
    reader: &BarrierPlanReader<'_, '_>,
) -> Result<Option<u64>, SlabError> {
    let mut index = 0usize;
    let mut last_stamp = None;
    visit_barrier_plan(plan, root, reader, &mut |item| {
        let (kind, stamp) = item?;
        if index >= RCU_QUEUE_CAP
            && matches!(kind, RcuKind::Sheaf(_, _) | RcuKind::SheafNoBarn(_, _))
        {
            return Err(SlabError::RcuQueueOverflow);
        }
        index += 1;
        last_stamp = Some(stamp);
        Ok(())
    })?;
    Ok(last_stamp)
}

fn push_barrier_plan(
    plan: &mut [BarrierPlanNode; BARRIER_PLAN_CAP],
    next: &mut usize,
    node: BarrierPlanNode,
) -> usize {
    let index = *next;
    plan[index] = node;
    *next += 1;
    index
}

/// Preflight the complete sequence of offline migrations before the first
/// token is changed.  Each plan leaf refers to an original queue range; each
/// concat node is source-done + old destination + source-pending.  This is a
/// read-only rope, not a second callback store, and its depth is bounded by
/// the possible-CPU count.
fn preflight_barrier_migrations(
    state: &SlubState,
    model: &BuddyObjModel<'_>,
    destination: usize,
    barrier_id: u64,
) -> Result<(), SlabError> {
    let reader = BarrierPlanReader { state, model };
    let read = RcuContext::new(model, &state.rcu_barriers);
    let mut plan = [BarrierPlanNode::Empty; BARRIER_PLAN_CAP];
    let mut next_node = 1usize;
    let dst_queue = state.rcu_for_cpu_ref(destination)?;
    let destination_len = dst_queue.pending_len();
    plan[0] = BarrierPlanNode::Leaf(BarrierPlanLeaf {
        cpu: destination,
        start: 0,
        len: destination_len,
        token: None,
    });
    let mut root = 0usize;
    let mut sim_last = check_barrier_plan(&plan, root, &reader)?;
    let dst_completed_gp = dst_queue.completed_gp;
    let dst_waiting = dst_queue.waiting.is_some();
    let mut sim_not_before = dst_queue.not_before;

    for cpu in 0..NR_POSSIBLE_CPUS {
        if state.cpu_online[cpu] {
            continue;
        }
        let source = state.rcu_for_cpu_ref(cpu)?;
        let source_len = source.pending_len();
        if source_len == 0 {
            continue;
        }
        let done_original = source.done_prefix_ctx(&read)?;
        let token_stamp = source.last_stamp(&read)?;
        let token = (RcuKind::Barrier(barrier_id), token_stamp);
        let token_done = done_original == source_len;
        let done_leaf = BarrierPlanLeaf {
            cpu,
            start: 0,
            len: done_original,
            token: token_done.then_some(token),
        };
        let pending_leaf = BarrierPlanLeaf {
            cpu,
            start: done_original,
            len: source_len - done_original,
            token: (!token_done).then_some(token),
        };
        let done_node =
            push_barrier_plan(&mut plan, &mut next_node, BarrierPlanNode::Leaf(done_leaf));
        let pending_node = push_barrier_plan(
            &mut plan,
            &mut next_node,
            BarrierPlanNode::Leaf(pending_leaf),
        );
        // The done scratch and the old destination are separate private
        // FIFOs in the transfer.  Check both shapes, then the resulting
        // destination which becomes the next migration's old scratch.
        let _ = check_barrier_plan(&plan, done_node, &reader)?;
        let new_root = push_barrier_plan(
            &mut plan,
            &mut next_node,
            BarrierPlanNode::Concat(done_node, root, pending_node),
        );
        let _ = check_barrier_plan(&plan, new_root, &reader)?
            .ok_or(SlabError::ListCorrupt(PARTIAL_NULL))?;
        let final_last = if !token_done {
            let mut pend_stamp = dst_completed_gp
                .checked_add(1 + u64::from(dst_waiting))
                .ok_or(SlabError::RcuQueueOverflow)?;
            if sim_not_before != 0 && rcu::gp::ULONG_CMP_LT(pend_stamp, sim_not_before) {
                pend_stamp = sim_not_before;
            }
            if let Some(old_last) = sim_last {
                if rcu::gp::ULONG_CMP_LT(pend_stamp, old_last) {
                    pend_stamp = old_last;
                }
            }
            pend_stamp
        } else {
            sim_last.unwrap_or(dst_completed_gp)
        };
        let next_stamp = final_last
            .checked_add(1)
            .ok_or(SlabError::RcuQueueOverflow)?;
        if sim_not_before == 0 || rcu::gp::ULONG_CMP_LT(sim_not_before, next_stamp) {
            sim_not_before = next_stamp;
        }
        sim_last = Some(final_last);
        root = new_root;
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

    let mut offline_count = 0usize;
    let mut required = state.rcu_for_cpu_ref(destination)?.pending_len();
    let mut has_linked = state.rcu_for_cpu_ref(destination)?.linked != 0;
    for cpu in 0..NR_POSSIBLE_CPUS {
        if state.cpu_online[cpu] || state.rcu_for_cpu_ref(cpu)?.pending_len() == 0 {
            continue;
        }
        offline_count += 1;
        let source = state.rcu_for_cpu_ref(cpu)?;
        has_linked |= source.linked != 0;
        required = required
            .checked_add(
                source
                    .pending_len()
                    .checked_add(1)
                    .ok_or(SlabError::RcuQueueOverflow)?,
            )
            .ok_or(SlabError::RcuQueueOverflow)?;
    }
    // Preserve the original inline-only aggregate failure.  A queue which
    // already owns a linked continuation opts into the lossless linked
    // representation checked by the plan below.
    if required > RCU_QUEUE_CAP && !has_linked {
        return Err(SlabError::RcuQueueOverflow);
    }
    validate_distinct_slabs(state, model)?;

    // Validate every source and destination before the first token is
    // entrained.  This also makes the multi-source, within-bound path
    // atomic with respect to malformed chains and slab records.
    for cpu in 0..NR_POSSIBLE_CPUS {
        if state.cpu_online[cpu] || state.rcu_for_cpu_ref(cpu)?.pending_len() == 0 {
            continue;
        }
        let (src, dst, barriers) = state.rcu_pair_and_barriers(cpu, destination)?;
        let context = RcuContextMut::new(model, barriers);
        let read = context.read();
        src.validate_continuations_ctx(&read)?;
        dst.validate_continuations_ctx(&read)?;
        let _ = src.done_prefix_ctx(&read)?;
        validate_inline_slabs(src, &read)?;
        validate_inline_slabs(dst, &read)?;
    }
    let mut barrier_total = 0usize;
    for cpu in 0..NR_POSSIBLE_CPUS {
        let (queue, barriers) = state.rcu_and_barriers(cpu)?;
        let context = RcuContextMut::new(model, barriers);
        barrier_total = barrier_total
            .checked_add(count_barriers(queue, &context.read())?)
            .ok_or(SlabError::RcuQueueOverflow)?;
    }
    barrier_total = barrier_total
        .checked_add(offline_count)
        .ok_or(SlabError::RcuQueueOverflow)?;
    if barrier_total > RCU_BARRIER_CAP {
        return Err(SlabError::RcuQueueOverflow);
    }
    let barrier_id = state
        .next_rcu_barrier_id
        .checked_add(1)
        .ok_or(SlabError::RcuQueueOverflow)?;
    if offline_count != 0 {
        preflight_barrier_migrations(state, model, destination, barrier_id)?;
    }
    for cpu in 0..NR_POSSIBLE_CPUS {
        if !state.cpu_online[cpu] && state.rcu_for_cpu_ref(cpu)?.pending_len() != 0 {
            migrate_rcu_callbacks(state, model, cpu, destination, barrier_id)?;
        }
    }
    state.next_rcu_barrier_id = barrier_id;
    for cpu in 0..NR_POSSIBLE_CPUS {
        state.with_cpu(cpu, |state| rcu_barrier_on_cpu(state, model, zonelist))?;
    }
    Ok(())
}
