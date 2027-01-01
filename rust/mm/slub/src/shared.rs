// SPDX-License-Identifier: GPL-2.0-only
//! Shared ownership for the SLUB state and its buddy model.
//!
//! Whole-state/model mutation is serialized by a read/write lock.  Explicit
//! per-CPU deferred-queue readers can share that lock; whole-state delivery
//! remains exclusive.  This is an ownership foundation, not a complete SMP
//! scheduler.

use buddy::BuddyObjModel;
use core::cell::{Cell, UnsafeCell};
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::cache::KmemCache;
use crate::defer::{
    defer_free_on_cpu as defer_free_on_cpu_impl,
    defer_rcu_sheaf_on_cpu as defer_rcu_sheaf_on_cpu_impl, deliver_queued_object,
    deliver_queued_sheaf,
};
use crate::free::try_free_to_pcs;
use crate::lock::{CpuLock, CpuState};
use crate::rcu::RcuQueue;
use crate::sheaf::{
    __refill_objects_node, __refill_objects_node_with_flags, __slab_free,
    __slab_try_return_freelist, alloc_from_pcs, get_partial_node_bulk,
    get_partial_node_bulk_with_flags, return_refill_remainder,
    return_refill_remainder_with_snapshot, try_return_freelist_with_snapshot, virt_to_slab,
    DetachedFreelist, PartialBulkContext, SlabFreeState, SlubState, NR_POSSIBLE_CPUS, NUMA_MEM_ID,
    SHEAF_BOOTSTRAP, SHEAF_NONE,
};
use crate::slab::{
    object_index, CacheRegistry, NodeLists, SlabError, SlabVmstat, CACHE_CAP, MAX_OBJS_PER_SLAB,
    NUMA_NO_NODE,
};

/// Field-split state used by the shared slow-free path. The node guard owns
/// the list/RCU/vmstat fields and the model guard owns the buddy model; the
/// registry is read-only after initialization.
struct SharedFreeState<'a> {
    registry: &'a CacheRegistry,
    node_lists: &'a mut [NodeLists; CACHE_CAP],
    rcu: &'a mut RcuQueue,
    barriers: &'a mut [crate::rcu::RcuBarrierNode; crate::rcu::RCU_BARRIER_CAP],
    vmstat: &'a mut SlabVmstat,
    restore_error: &'a Cell<Option<SlabError>>,
}

impl crate::sheaf::sealed::Sealed for SharedFreeState<'_> {}

impl SlabFreeState for SharedFreeState<'_> {
    fn cache_snapshot(&self, cache_id: u32) -> Result<KmemCache, SlabError> {
        Ok(*self.registry.get(cache_id)?)
    }

    fn node_lists(&mut self) -> &mut [NodeLists; CACHE_CAP] {
        &mut *self.node_lists
    }

    fn rcu(&mut self) -> &mut RcuQueue {
        &mut *self.rcu
    }

    fn defer_slab_rcu(
        &mut self,
        model: &mut BuddyObjModel<'_>,
        pfn: u64,
        cache_id: u32,
    ) -> Result<(), SlabError> {
        let SharedFreeState { rcu, barriers, .. } = self;
        rcu.defer_slab_ctx(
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
        let SharedFreeState { rcu, barriers, .. } = self;
        let context = crate::rcu::RcuContext::new(model, barriers);
        rcu.validate_slab_defer_ctx(pfn, &context)
    }

    fn vmstat(&mut self) -> &mut SlabVmstat {
        &mut *self.vmstat
    }

    fn record_restore_error(&self, error: SlabError) {
        self.restore_error.set(Some(error));
    }
}

/// A shared owner for one `SlubState` and one buddy model.
///
/// Whole-state/model mutation uses the write guard; explicit per-CPU queue
/// readers use the read guard and `DeferredWork`'s internal lock. Fast
/// per-CPU allocation additionally uses its lock owner and the independent
/// sheaf-pool writer guard. No reference into either object escapes a method,
/// and error returns leave both objects owned by this wrapper for retry or
/// teardown.
pub struct SharedSlub<'a> {
    state: UnsafeCell<SlubState>,
    model: UnsafeCell<BuddyObjModel<'a>>,
    lock: SharedLock,
    pool_lock: SharedLock,
    node_lock: SharedLock,
    model_lock: SharedLock,
}

// SAFETY: `model` is mutably accessed only under the write guard. Whole-state
// mutation of `state` uses that guard too; the allocation fast path's only
// mutable state field is `sheaf_pool`, protected by the independent pool
// writer guard in addition to the state read guard. The read guard accesses
// deferred queues and atomic preemption/IRQ state while whole-state mutation
// is excluded. Per-CPU records are read under their explicit owner, and no
// whole-state mutable reference is formed. IRQ-word writes are restricted to
// the elected delivery owner, and no reference into either object escapes.
// Writer exclusion and reader counts prevent aliasing with whole-state
// mutation, including on error and unwind paths.
#[allow(unsafe_code)]
unsafe impl Sync for SharedSlub<'_> {}

const LOCK_WRITER: usize = 1 << (usize::BITS - 1);
const LOCK_PENDING: usize = 1 << (usize::BITS - 2);
const LOCK_READERS: usize = LOCK_PENDING - 1;

/// A reader/writer lock for the shared state/model owner. Readers may
/// access internally locked per-CPU queues; writers exclude every reader
/// and every other writer for whole-state/model mutation.
///
/// One atomic word makes admission and publication a single CAS decision.
/// The low bits count readers; PENDING stops new readers while a writer
/// drains them, and WRITER denotes the exclusive guard.
struct SharedLock {
    state: AtomicUsize,
}

impl SharedLock {
    const fn new() -> Self {
        Self {
            state: AtomicUsize::new(0),
        }
    }

    fn read_acquire(&self) -> ReadGuard<'_> {
        loop {
            let state = self.state.load(Ordering::Acquire);
            if state & (LOCK_WRITER | LOCK_PENDING) != 0 {
                core::hint::spin_loop();
                continue;
            }
            assert!(
                state & LOCK_READERS != LOCK_READERS,
                "SharedLock reader count overflow"
            );
            // The CAS rechecks the complete state. A concurrent writer
            // election therefore either wins before admission or waits for
            // this reader; no separate flag can be observed stale.
            if self
                .state
                .compare_exchange_weak(state, state + 1, Ordering::Acquire, Ordering::Acquire)
                .is_ok()
            {
                return ReadGuard { lock: self };
            }
        }
    }

    fn write_acquire(&self) -> SharedGuard<'_> {
        'election: loop {
            let mut state = self.state.load(Ordering::Acquire);
            // Elect one writer and stop new readers before waiting for the
            // existing reader count to drain.
            loop {
                if state & (LOCK_WRITER | LOCK_PENDING) != 0 {
                    core::hint::spin_loop();
                    state = self.state.load(Ordering::Acquire);
                    continue;
                }
                match self.state.compare_exchange_weak(
                    state,
                    state | LOCK_PENDING,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                ) {
                    Ok(_) => break,
                    Err(current) => {
                        state = current;
                        core::hint::spin_loop();
                    }
                }
            }
            loop {
                let current = self.state.load(Ordering::Acquire);
                if current & LOCK_READERS != 0 {
                    core::hint::spin_loop();
                    continue;
                }
                if current == LOCK_PENDING {
                    // No reader can enter while PENDING is set. Publish the
                    // writer with the same atomic transition that observed
                    // the zero count; a lost election simply retries.
                    if self
                        .state
                        .compare_exchange(
                            LOCK_PENDING,
                            LOCK_WRITER,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        )
                        .is_ok()
                    {
                        return SharedGuard { lock: self };
                    }
                    continue;
                }
                // A writer appeared or the election was lost. Do not form a
                // guard from an unexpected state; restart the election.
                continue 'election;
            }
        }
    }
}

struct SharedGuard<'a> {
    lock: &'a SharedLock,
}

impl Drop for SharedGuard<'_> {
    fn drop(&mut self) {
        self.lock.state.store(0, Ordering::Release);
    }
}

struct ReadGuard<'a> {
    lock: &'a SharedLock,
}

impl Drop for ReadGuard<'_> {
    fn drop(&mut self) {
        self.lock.state.fetch_sub(1, Ordering::Release);
    }
}

/// Owns one shared per-(cache, CPU) sheaf lock and its preemption bracket.
/// Normal exits use `unlock` so an unlock error is not hidden; unwinding uses
/// `Drop` to make a best-effort cleanup while the original panic is retained.
/// A failed owner unlock leaves both the owner and preemption depth intact for
/// explicit recovery. Preemption is released only after a successful unlock.
struct SharedSheafLockGuard<'a> {
    lock: &'a CpuLock,
    cpu: &'a CpuState,
    owner: usize,
    active: bool,
}

impl<'a> SharedSheafLockGuard<'a> {
    fn acquire(lock: &'a CpuLock, cpu: &'a CpuState, owner: usize) -> Option<Self> {
        // __local_trylock disables preemption before observing the lock.
        // The owner CAS publishes that increment to acquire observers.
        if !cpu.try_disable_preempt() {
            return None;
        }
        if !lock.trylock_shared(owner) {
            cpu.sub_preempt_depth();
            return None;
        }
        Some(Self {
            lock,
            cpu,
            owner,
            active: true,
        })
    }

    fn unlock(mut self) -> Result<(), SlabError> {
        self.lock.unlock_shared(self.owner)?;
        self.cpu.sub_preempt_depth();
        self.active = false;
        Ok(())
    }
}

impl Drop for SharedSheafLockGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            if self.lock.unlock_shared(self.owner).is_ok() {
                self.cpu.sub_preempt_depth();
            }
            self.active = false;
        }
    }
}

/// Restores IRQ state and completes delivery on every exit, including
/// unwinding.  Scoped operation guards drop before cleanup reacquires the
/// read guard; the elected owner retains the atomic IRQ word through restore.
struct DeliveryCleanup<'a, 'b> {
    shared: &'a SharedSlub<'b>,
    cpu: usize,
    saved_irq: bool,
    rearm: bool,
    #[cfg(test)]
    before_restore: Option<&'a dyn Fn(&SharedSlub<'b>)>,
}

#[allow(unsafe_code)]
impl Drop for DeliveryCleanup<'_, '_> {
    fn drop(&mut self) {
        // Keep whole-state mutation excluded through both cleanup phases. The
        // active delivery owner alone does not stop a whole-state writer from
        // intervening between IRQ-work completion and IRQ restoration.
        let _guard = self.shared.read_guard();
        {
            // SAFETY: `_guard` excludes whole-state mutation; the queue's own
            // lock and atomic IRQ work protect completion and re-arming.
            let state = unsafe { &*self.shared.state.get() };
            if self.rearm {
                state.deferred[self.cpu].rearm_delivery();
            }
            // Clear BUSY as the pin does, but retain the active delivery
            // owner until the IRQ state has been restored.
            state.deferred[self.cpu].finish_irq_work();
        }
        #[cfg(test)]
        if let Some(hook) = self.before_restore {
            hook(self.shared);
        }
        {
            // SAFETY: the same `_guard` excludes whole-state mutation while
            // the active owner restores IRQ state and is then released.
            let state = unsafe { &*self.shared.state.get() };
            state.cpus[self.cpu].restore_interrupts_enabled(self.saved_irq);
            state.deferred[self.cpu].release_delivery();
        }
    }
}

#[allow(unsafe_code)]
impl<'a> SharedSlub<'a> {
    pub fn new(state: SlubState, model: BuddyObjModel<'a>) -> Self {
        Self {
            state: UnsafeCell::new(state),
            model: UnsafeCell::new(model),
            lock: SharedLock::new(),
            pool_lock: SharedLock::new(),
            node_lock: SharedLock::new(),
            model_lock: SharedLock::new(),
        }
    }

    fn guard(&self) -> SharedGuard<'_> {
        self.lock.write_acquire()
    }

    fn read_guard(&self) -> ReadGuard<'_> {
        self.lock.read_acquire()
    }

    fn pool_guard(&self) -> SharedGuard<'_> {
        self.pool_lock.write_acquire()
    }

    fn node_guard(&self) -> SharedGuard<'_> {
        self.node_lock.write_acquire()
    }

    fn model_guard(&self) -> SharedGuard<'_> {
        self.model_lock.write_acquire()
    }

    fn record_restore_error(&self, error: SlabError) {
        let _guard = self.guard();
        // SAFETY: the write guard excludes every reader and other writer;
        // the restore-error cell is only changed under this guard.
        unsafe { &*self.state.get() }.set_restore_error(error);
    }

    /// Allocate through the pinned per-CPU fast path, retaining the existing
    /// serialized empty-main replacement as the slow-path fallback.
    pub fn alloc_from_pcs_on_cpu(
        &self,
        cpu: usize,
        cache_id: u32,
        zonelist: &[usize],
        gfp: u32,
        alloc_flags: u32,
        node: i32,
    ) -> Result<Option<u64>, SlabError> {
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        match self.try_alloc_from_pcs_fast(cpu, cache_id, node)? {
            Some(object) => Ok(object),
            None => {
                let _guard = self.guard();
                // SAFETY: the write guard excludes every reader and other
                // writer, so both objects can be mutably borrowed for the
                // existing replacement operation.
                let state = unsafe { &mut *self.state.get() };
                let model = unsafe { &mut *self.model.get() };
                state.with_cpu(cpu, |state| {
                    alloc_from_pcs(state, model, zonelist, cache_id, gfp, alloc_flags, node)
                })
            }
        }
    }

    /// Try only the non-empty main-sheaf fast path. `Ok(None)` requests the
    /// serialized replacement fallback; `Ok(Some(result))` is complete.
    fn try_alloc_from_pcs_fast(
        &self,
        cpu: usize,
        cache_id: u32,
        node: i32,
    ) -> Result<Option<Option<u64>>, SlabError> {
        let mut restore_error = None;
        let result = (|| -> Result<Option<Option<u64>>, SlabError> {
            let _state_guard = self.read_guard();
            let _pool_guard = self.pool_guard();
            let state_ptr = self.state.get();
            // SAFETY: the state read guard excludes whole-state writers and
            // the pool writer guard excludes every other pool user. Registry
            // and per-CPU records are read-only here. The per-(cache, CPU)
            // owner excludes competing fast paths, and only `sheaf_pool` is
            // mutably projected. No whole-state reference is formed.
            if node != NUMA_NO_NODE && node != NUMA_MEM_ID {
                return Ok(Some(None));
            }
            let registry = unsafe { &*core::ptr::addr_of!((*state_ptr).registry) };
            let _ = registry.get(cache_id)?;
            let lock =
                unsafe { &*core::ptr::addr_of!((*state_ptr).sheaf_locks[cache_id as usize][cpu]) };
            let cpu_state = unsafe { &*core::ptr::addr_of!((*state_ptr).cpus[cpu]) };
            let guard = match SharedSheafLockGuard::acquire(lock, cpu_state, cpu) {
                Some(guard) => guard,
                None => return Ok(Some(None)),
            };
            let operation = (|| -> Result<Option<u64>, SlabError> {
                let pcs = unsafe {
                    let percpu =
                        core::ptr::addr_of!((*state_ptr).cache_sheaves[cache_id as usize].percpu);
                    let array = &*percpu;
                    &*array.ptr(cpu)
                };
                let main = pcs.main;
                if main == SHEAF_NONE {
                    return Err(SlabError::SheafIdInvalid(SHEAF_NONE));
                }
                let pool = unsafe { &mut *core::ptr::addr_of_mut!((*state_ptr).sheaf_pool) };
                let main_size = if main == SHEAF_BOOTSTRAP {
                    0
                } else {
                    pool.get(main)?.size
                };
                if main_size == 0 {
                    return Ok(None);
                }
                let object = {
                    let sheaf = pool.get(main)?;
                    sheaf.objects[(sheaf.size - 1) as usize]
                };
                pool.get_mut(main)?.size -= 1;
                Ok(Some(object))
            })();
            let unlock = guard.unlock();
            match (operation, unlock) {
                (Ok(None), Ok(())) => Ok(None),
                (Ok(None), Err(error)) => Err(error),
                (Ok(Some(object)), Ok(())) => Ok(Some(Some(object))),
                (Ok(Some(_)), Err(error)) => Err(error),
                (Err(error), Ok(())) => Err(error),
                (Err(original), Err(restore)) => {
                    restore_error = Some(original);
                    Err(restore)
                }
            }
        })();
        if let Some(original) = restore_error {
            self.record_restore_error(original);
        }
        result
    }

    fn with_shared_free_state<T>(
        &self,
        f: impl FnOnce(&mut SharedFreeState<'_>, &mut BuddyObjModel<'_>) -> Result<T, SlabError>,
    ) -> Result<T, SlabError> {
        // Take a guarded snapshot of the execution CPU, then release the
        // guard before the operation's field projections. The snapshot is
        // the queue-selection input; no reference into the state escapes it.
        let cpu = {
            let _guard = self.read_guard();
            unsafe { (*self.state.get()).current_cpu }
        };
        self.with_shared_free_state_on_cpu(cpu, f)
    }

    fn with_shared_free_state_on_cpu<T>(
        &self,
        cpu: usize,
        f: impl FnOnce(&mut SharedFreeState<'_>, &mut BuddyObjModel<'_>) -> Result<T, SlabError>,
    ) -> Result<T, SlabError> {
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        let _state_guard = self.read_guard();
        let _node_guard = self.node_guard();
        let _model_guard = self.model_guard();
        let state_ptr = self.state.get();
        let model_ptr = self.model.get();
        // SAFETY: the state read guard excludes whole-state writers. The node
        // guard owns node_lists/rcu/vmstat/restore_error and the model guard
        // owns the buddy model. Each mutable field is projected separately;
        // no whole-state mutable reference is formed.
        let registry = unsafe { &*core::ptr::addr_of!((*state_ptr).registry) };
        let node_lists = unsafe { &mut *core::ptr::addr_of_mut!((*state_ptr).node_lists) };
        let rcu = if cpu == 0 {
            unsafe { &mut *core::ptr::addr_of_mut!((*state_ptr).rcu) }
        } else {
            unsafe { &mut *core::ptr::addr_of_mut!((*state_ptr).rcu_secondary[cpu - 1]) }
        };
        let barriers = unsafe { &mut *core::ptr::addr_of_mut!((*state_ptr).rcu_barriers) };
        let vmstat = unsafe { &mut *core::ptr::addr_of_mut!((*state_ptr).vmstat) };
        let restore_error = unsafe { &*core::ptr::addr_of!((*state_ptr).restore_error) };
        let mut free_state = SharedFreeState {
            registry,
            node_lists,
            rcu,
            barriers,
            vmstat,
            restore_error,
        };
        let model = unsafe { &mut *model_ptr };
        f(&mut free_state, model)
    }

    /// Free through the pinned per-CPU entry, retaining the serialized fast
    /// check and using the field-split slow path when PCS return declines.
    pub fn kmem_cache_free_on_cpu(
        &self,
        cpu: usize,
        cache_id: u32,
        zonelist: &[usize],
        object: u64,
    ) -> Result<(), SlabError> {
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        let fast = {
            let _guard = self.guard();
            // SAFETY: the write guard excludes every reader and other writer,
            // so the existing fast-free operation has exclusive state/model.
            let state = unsafe { &mut *self.state.get() };
            let model = unsafe { &mut *self.model.get() };
            state.with_cpu(cpu, |state| {
                let base_pfn = virt_to_slab(model, object)?;
                let rec_cache = crate::slabmem::cache_id(model, base_pfn)?;
                if rec_cache != cache_id {
                    return Err(SlabError::ObjectCacheMismatch(object, cache_id, rec_cache));
                }
                try_free_to_pcs(state, model, zonelist, cache_id, base_pfn, object)
            })?
        };
        if fast {
            return Ok(());
        }
        self.slab_free_slow_on_cpu(cpu, cache_id, object)
    }

    fn slab_free_slow_on_cpu(
        &self,
        cpu: usize,
        cache_id: u32,
        object: u64,
    ) -> Result<(), SlabError> {
        self.with_shared_free_state_on_cpu(cpu, |free_state, model| {
            let base_pfn = virt_to_slab(model, object)?;
            let rec_cache = crate::slabmem::cache_id(model, base_pfn)?;
            if rec_cache != cache_id {
                return Err(SlabError::ObjectCacheMismatch(object, cache_id, rec_cache));
            }
            let s = free_state.cache_snapshot(cache_id)?;
            let obj_idx = object_index(base_pfn, s.size, object)?;
            let mut chain = [0; MAX_OBJS_PER_SLAB];
            chain[0] = obj_idx;
            let df = DetachedFreelist {
                cache_id,
                base_pfn,
                chain,
                chain_len: 1,
            };
            __slab_free(free_state, model, df)
        })
    }

    /// Return a detached freelist through the field-split optimistic path.
    pub fn try_return_freelist_shared(
        &self,
        cache_id: u32,
        base_pfn: u64,
        head: i32,
        cnt: u32,
    ) -> Result<bool, SlabError> {
        self.with_shared_free_state(|state, model| {
            __slab_try_return_freelist(state, model, cache_id, base_pfn, head, cnt)
        })
    }

    /// Snapshot-form of the field-split optimistic return. A stale pair
    /// returns `false` without changing the record or partial list.
    pub fn try_return_freelist_with_snapshot_shared(
        &self,
        cache_id: u32,
        base_pfn: u64,
        head: i32,
        cnt: u32,
        old: crate::slabmem::FreelistSnapshot,
    ) -> Result<bool, SlabError> {
        self.with_shared_free_state(|state, model| {
            try_return_freelist_with_snapshot(state, model, cache_id, base_pfn, head, cnt, old)
        })
    }

    /// Collect a node-partial prefix through the field-split node/model owners.
    /// The operation is the same production scan and bulk move as the serialized
    /// entry; the guard helper supplies exclusive ownership of both inputs.
    pub fn get_partial_node_bulk_shared(
        &self,
        cache_id: u32,
        pc: &mut PartialBulkContext,
        min_objects: u32,
        max_objects: u32,
    ) -> Result<bool, SlabError> {
        self.with_shared_free_state(|state, model| {
            get_partial_node_bulk(state, model, cache_id, pc, min_objects, max_objects)
        })
    }

    /// Flags-aware shared partial collection. `allow_spin = false` preserves the
    /// pin's trylock decline without changing the partial chain or slab flags.
    pub fn get_partial_node_bulk_with_flags_shared(
        &self,
        cache_id: u32,
        pc: &mut PartialBulkContext,
        min_objects: u32,
        max_objects: u32,
        allow_spin: bool,
    ) -> Result<bool, SlabError> {
        self.with_shared_free_state(|state, model| {
            get_partial_node_bulk_with_flags(
                state,
                model,
                cache_id,
                pc,
                min_objects,
                max_objects,
                allow_spin,
            )
        })
    }

    /// Refill from the node-partial list through the field-split node/model
    /// owners. The full `refill_objects` wrapper remains serialized because its
    /// new-slab fallback needs additional allocation state.
    pub fn refill_objects_node_shared(
        &self,
        cache_id: u32,
        p: &mut [u64],
        min_objects: u32,
        max_objects: u32,
    ) -> Result<u32, SlabError> {
        self.with_shared_free_state(|state, model| {
            __refill_objects_node(state, model, cache_id, p, min_objects, max_objects)
        })
    }

    /// Flags-aware shared node refill. `allow_spin = false` preserves the
    /// pin's trylock decline before any detached-chain mutation.
    pub fn refill_objects_node_with_flags_shared(
        &self,
        cache_id: u32,
        p: &mut [u64],
        min_objects: u32,
        max_objects: u32,
        allow_spin: bool,
    ) -> Result<u32, SlabError> {
        self.with_shared_free_state(|state, model| {
            __refill_objects_node_with_flags(
                state,
                model,
                cache_id,
                p,
                min_objects,
                max_objects,
                allow_spin,
            )
        })
    }

    /// Return a detached refill remainder through the shared node/model
    /// owners.  The result distinguishes a successful optimistic return from
    /// completion of the conflict fallback.
    pub fn return_refill_remainder_shared(
        &self,
        cache_id: u32,
        base_pfn: u64,
        head: i32,
        count: u32,
    ) -> Result<bool, SlabError> {
        self.with_shared_free_state(|state, model| {
            return_refill_remainder(state, model, cache_id, base_pfn, head, count)
        })
    }

    /// Snapshot-form of the shared remainder return.  A stale pair takes the
    /// real fallback; no fault-injection hook or synthetic state transition is
    /// needed by the caller.
    pub fn return_refill_remainder_with_snapshot_shared(
        &self,
        cache_id: u32,
        base_pfn: u64,
        head: i32,
        count: u32,
        old: crate::slabmem::FreelistSnapshot,
    ) -> Result<bool, SlabError> {
        self.with_shared_free_state(|state, model| {
            return_refill_remainder_with_snapshot(
                state, model, cache_id, base_pfn, head, count, old,
            )
        })
    }

    /// Observe node-list lock, IRQ, and preemption state under the node guard.
    pub fn node_lock_observation_on_cpu(
        &self,
        cache_id: u32,
    ) -> Result<(bool, bool, u32), SlabError> {
        let _state_guard = self.read_guard();
        let _node_guard = self.node_guard();
        let state_ptr = self.state.get();
        // SAFETY: the read guard excludes whole-state writers and the node
        // guard protects list-lock state. The registry is read-only after init.
        let registry = unsafe { &*core::ptr::addr_of!((*state_ptr).registry) };
        let _ = registry.get(cache_id)?;
        let lists = unsafe { &*core::ptr::addr_of!((*state_ptr).node_lists[cache_id as usize]) };
        Ok((lists.list_lock.held, lists.irq_enabled, lists.preempt_depth))
    }

    /// Observe slab counters and partial-list ownership under both guards.
    pub fn slab_observation_on_cpu(
        &self,
        cache_id: u32,
        base_pfn: u64,
    ) -> Result<(u32, bool, usize, u64), SlabError> {
        let _state_guard = self.read_guard();
        let _node_guard = self.node_guard();
        let _model_guard = self.model_guard();
        let state_ptr = self.state.get();
        let model_ptr = self.model.get();
        // SAFETY: the node guard protects list boundaries and the model guard
        // protects slab records. The registry is read-only after init.
        let registry = unsafe { &*core::ptr::addr_of!((*state_ptr).registry) };
        let _ = registry.get(cache_id)?;
        let inuse = crate::slabmem::inuse(unsafe { &*model_ptr }, base_pfn)?;
        let on_partial = crate::slabmem::on_partial(unsafe { &*model_ptr }, base_pfn)?;
        let lists = unsafe { &*core::ptr::addr_of!((*state_ptr).node_lists[cache_id as usize]) };
        Ok((inuse, on_partial, lists.partial_len(), lists.partial_head()))
    }

    /// Observe one slab's freelist head and inuse count as one model-owned
    /// pair.  This reader does not acquire the node-list guard; the model
    /// guard excludes every shared model writer and the state read guard
    /// excludes whole-state mutation.
    pub fn freelist_observation(
        &self,
        cache_id: u32,
        base_pfn: u64,
    ) -> Result<(i32, u32), SlabError> {
        let _state_guard = self.read_guard();
        let _model_guard = self.model_guard();
        let state_ptr = self.state.get();
        // SAFETY: the read guard excludes whole-state writers and the model
        // guard owns the buddy record.  The registry is read-only after init.
        let registry = unsafe { &*core::ptr::addr_of!((*state_ptr).registry) };
        let _ = registry.get(cache_id)?;
        let model = unsafe { &*self.model.get() };
        let snapshot = crate::slabmem::pair_snapshot(model, base_pfn)?;
        let (inuse, _, _) = crate::slabmem::counters(snapshot.counters);
        Ok((snapshot.freelist as i64 as i32, inuse))
    }

    /// Observe one object's freepointer through the model-only guard.  The
    /// returned index is owned by the caller; no backing-byte reference
    /// escapes, and no node-list lock is needed for this model field.
    pub fn freepointer_observation(
        &self,
        cache_id: u32,
        base_pfn: u64,
        object: u32,
    ) -> Result<i32, SlabError> {
        let _state_guard = self.read_guard();
        let _model_guard = self.model_guard();
        let state_ptr = self.state.get();
        // SAFETY: the read guard excludes whole-state writers and the model
        // guard excludes model writers.  The registry supplies the pinned
        // stride/offset and remains read-only after initialization.
        let registry = unsafe { &*core::ptr::addr_of!((*state_ptr).registry) };
        let cache = registry.get(cache_id)?;
        let model = unsafe { &*self.model.get() };
        crate::slabmem::get_freepointer(model, base_pfn, cache.size, cache.offset, object)
    }

    /// Observe one slab's list links under the node and model guards.  This is
    /// a snapshot observation only; no link or model reference escapes.
    pub fn slab_list_links_on_cpu(
        &self,
        cache_id: u32,
        base_pfn: u64,
    ) -> Result<(u64, u64), SlabError> {
        let _state_guard = self.read_guard();
        let _node_guard = self.node_guard();
        let _model_guard = self.model_guard();
        let state_ptr = self.state.get();
        let model_ptr = self.model.get();
        // SAFETY: the read guard excludes whole-state writers, while the node
        // and model guards keep the list and its backing record coherent.
        let registry = unsafe { &*core::ptr::addr_of!((*state_ptr).registry) };
        let _ = registry.get(cache_id)?;
        let model = unsafe { &*model_ptr };
        Ok((
            crate::slabmem::list_next(model, base_pfn)?,
            crate::slabmem::list_prev(model, base_pfn)?,
        ))
    }

    /// Observe one per-CPU main/spare pair under its shared lock owner.
    pub fn percpu_sheaves_on_cpu(
        &self,
        cache_id: u32,
        cpu: usize,
    ) -> Result<(u64, u64), SlabError> {
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        let _state_guard = self.read_guard();
        let state_ptr = self.state.get();
        // SAFETY: the read guard excludes whole-state writers. The shared
        // owner makes the per-CPU record coherent with replacement callers.
        let registry = unsafe { &*core::ptr::addr_of!((*state_ptr).registry) };
        let _ = registry.get(cache_id)?;
        let lock =
            unsafe { &*core::ptr::addr_of!((*state_ptr).sheaf_locks[cache_id as usize][cpu]) };
        let cpu_state = unsafe { &*core::ptr::addr_of!((*state_ptr).cpus[cpu]) };
        let guard = SharedSheafLockGuard::acquire(lock, cpu_state, cpu)
            .ok_or(SlabError::LocalLockContended)?;
        let pcs = unsafe {
            let percpu = core::ptr::addr_of!((*state_ptr).cache_sheaves[cache_id as usize].percpu);
            let array = &*percpu;
            &*array.ptr(cpu)
        };
        let value = (pcs.main, pcs.spare);
        guard.unlock()?;
        Ok(value)
    }

    /// Observe a main sheaf's object count with the pool writer guard held.
    pub fn main_size_on_cpu(&self, cache_id: u32, cpu: usize) -> Result<u32, SlabError> {
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        let _state_guard = self.read_guard();
        let _pool_guard = self.pool_guard();
        let state_ptr = self.state.get();
        // SAFETY: the read guard excludes whole-state writers and the pool
        // guard excludes other pool users. The per-CPU record is read-only.
        let registry = unsafe { &*core::ptr::addr_of!((*state_ptr).registry) };
        let _ = registry.get(cache_id)?;
        let pcs = unsafe {
            let percpu = core::ptr::addr_of!((*state_ptr).cache_sheaves[cache_id as usize].percpu);
            let array = &*percpu;
            &*array.ptr(cpu)
        };
        let main = pcs.main;
        if main == SHEAF_BOOTSTRAP {
            return Ok(0);
        }
        let pool = unsafe { &mut *core::ptr::addr_of_mut!((*state_ptr).sheaf_pool) };
        Ok(pool.get(main)?.size)
    }

    /// Observe the atomic owner of one per-(cache, CPU) sheaf lock.
    pub fn sheaf_owner_on_cpu(&self, cache_id: u32, cpu: usize) -> Result<usize, SlabError> {
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        let _state_guard = self.read_guard();
        let state_ptr = self.state.get();
        // SAFETY: the read guard excludes whole-state writers and the owner
        // word is atomic.
        let registry = unsafe { &*core::ptr::addr_of!((*state_ptr).registry) };
        let _ = registry.get(cache_id)?;
        let lock =
            unsafe { &*core::ptr::addr_of!((*state_ptr).sheaf_locks[cache_id as usize][cpu]) };
        Ok(lock.shared_owner())
    }

    /// Queue an object through the unchanged production defer operation.
    pub fn defer_free(&self, cache_id: u32, object: u64) -> Result<bool, SlabError> {
        let _guard = self.read_guard();
        // SAFETY: `_guard` excludes whole-state mutation; the explicit helper
        // uses only the atomic preemption counter and locked queue.
        let state = unsafe { &*self.state.get() };
        let cpu = state.current_cpu;
        defer_free_on_cpu_impl(state, cpu, cache_id, object)
    }

    /// Queue an object on an explicit CPU through the production defer
    /// operation.  The shared state/model lock still serializes the call;
    /// this selects the queue without changing `current_cpu`.
    pub fn defer_free_on_cpu(
        &self,
        cpu: usize,
        cache_id: u32,
        object: u64,
    ) -> Result<bool, SlabError> {
        let _guard = self.read_guard();
        // SAFETY: `_guard` keeps whole-state mutation excluded; the queue's
        // own lock and the atomic preemption counter protect shared state.
        defer_free_on_cpu_impl(unsafe { &*self.state.get() }, cpu, cache_id, object)
    }

    /// Queue a sheaf through the unchanged production defer operation.
    pub fn defer_rcu_sheaf(&self, cache_id: u32, sheaf_id: u64) -> Result<bool, SlabError> {
        let _guard = self.read_guard();
        // SAFETY: `_guard` excludes whole-state mutation; the queue's own
        // lock and atomic IRQ work protect the shared operation.
        let state = unsafe { &*self.state.get() };
        let cpu = state.current_cpu;
        defer_rcu_sheaf_on_cpu_impl(state, cpu, cache_id, sheaf_id)
    }

    /// Queue a sheaf on an explicit CPU without changing `current_cpu`.
    pub fn defer_rcu_sheaf_on_cpu(
        &self,
        cpu: usize,
        cache_id: u32,
        sheaf_id: u64,
    ) -> Result<bool, SlabError> {
        let _guard = self.read_guard();
        // SAFETY: `_guard` keeps whole-state mutation excluded; the queue's
        // own lock protects its mutable state and IRQ work is atomic.
        defer_rcu_sheaf_on_cpu_impl(unsafe { &*self.state.get() }, cpu, cache_id, sheaf_id)
    }

    fn begin_deferred_delivery(
        &self,
        cpu: Option<usize>,
        #[cfg(test)] before_disable: Option<&dyn Fn(&Self)>,
    ) -> Result<Option<(usize, bool)>, SlabError> {
        // Keep whole-state mutation excluded across delivery election, IRQ
        // disable, and initial object-batch detach so a writer cannot
        // intervene between `begin_delivery` and disabling interrupts.
        let _guard = self.read_guard();
        // SAFETY: `_guard` excludes whole-state mutation; delivery election
        // and batch detach use the queue lock, and the elected owner performs
        // the atomic IRQ transition.
        let state = unsafe { &*self.state.get() };
        let cpu = match cpu {
            Some(cpu) => cpu,
            None => state.current_cpu,
        };
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        if !state.deferred[cpu].begin_delivery() {
            return Ok(None);
        }
        #[cfg(test)]
        if let Some(hook) = before_disable {
            hook(self);
        }
        let saved_irq = state.cpus[cpu].replace_interrupts_enabled(false);
        state.deferred[cpu].begin_object_batch();
        Ok(Some((cpu, saved_irq)))
    }

    /// Drain one explicit CPU's deferred work while allowing producers to
    /// enqueue between entries.  Queue operations use the read guard;
    /// whole-state/model mutations use the write guard for one entry only.
    fn run_deferred_work_shared(
        &self,
        cpu: Option<usize>,
        _zonelist: &[usize],
    ) -> Result<(usize, usize), SlabError> {
        let Some((cpu, saved_irq)) = self.begin_deferred_delivery(
            cpu,
            #[cfg(test)]
            None,
        )?
        else {
            return Ok((0, 0));
        };
        let mut cleanup = DeliveryCleanup {
            shared: self,
            cpu,
            saved_irq,
            rearm: true,
            #[cfg(test)]
            before_restore: None,
        };
        let mut object_count = 0usize;
        let mut sheaf_count = 0usize;
        let result = (|| -> Result<(), SlabError> {
            loop {
                let entry = {
                    let _guard = self.read_guard();
                    // SAFETY: `_guard` excludes whole-state mutation while
                    // the current owned entry is observed.
                    let state = unsafe { &*self.state.get() };
                    state.deferred[cpu].take_object_for_delivery()
                };
                let Some((_, object)) = entry else {
                    break;
                };
                {
                    let _guard = self.guard();
                    // SAFETY: `_guard` grants exclusive state/model access
                    // for this single production free operation.
                    let state = unsafe { &mut *self.state.get() };
                    let model = unsafe { &mut *self.model.get() };
                    deliver_queued_object(state, model, cpu, object)?;
                }
                object_count += 1;
            }
            loop {
                let entry = {
                    let _guard = self.read_guard();
                    // SAFETY: `_guard` excludes whole-state mutation while
                    // the next sheaf ownership is transferred.
                    let state = unsafe { &*self.state.get() };
                    state.deferred[cpu].take_sheaf_for_delivery()
                };
                let Some((cache_id, sheaf_id)) = entry else {
                    break;
                };
                {
                    let _guard = self.guard();
                    // SAFETY: `_guard` grants exclusive state access for both
                    // the RCU enqueue onto `cpu` and retirement of the claimed
                    // sheaf entry.
                    let state = unsafe { &mut *self.state.get() };
                    deliver_queued_sheaf(state, cpu, cache_id, sheaf_id)?;
                }
                sheaf_count += 1;
            }
            Ok(())
        })();
        cleanup.rearm = result.is_err();
        result.map(|_| (object_count, sheaf_count))
    }

    /// Deliver deferred work through the unchanged production drain operation.
    pub fn run_deferred_work(&self, zonelist: &[usize]) -> Result<(usize, usize), SlabError> {
        self.run_deferred_work_shared(None, zonelist)
    }

    /// Deliver deferred work on an explicit CPU through the production
    /// drain operation.  Producers may enqueue between entries; the previous
    /// global CPU context is never changed.
    pub fn run_deferred_work_on_cpu(
        &self,
        cpu: usize,
        zonelist: &[usize],
    ) -> Result<(usize, usize), SlabError> {
        self.run_deferred_work_shared(Some(cpu), zonelist)
    }

    /// Number of objects awaiting delivery on the current CPU.
    pub fn pending_len(&self) -> usize {
        let _guard = self.read_guard();
        // SAFETY: `_guard` holds the shared state/model lock for this access.
        let state = unsafe { &*self.state.get() };
        state.deferred[state.current_cpu].pending_len()
    }

    /// Number of objects awaiting delivery on an explicit CPU.
    pub fn pending_len_on_cpu(&self, cpu: usize) -> Result<usize, SlabError> {
        let _guard = self.read_guard();
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        // SAFETY: `_guard` holds the shared state/model lock for this access.
        let state = unsafe { &*self.state.get() };
        Ok(state.deferred[cpu].pending_len())
    }

    /// Number of sheaves awaiting delivery on an explicit CPU.
    pub fn sheaf_pending_len_on_cpu(&self, cpu: usize) -> Result<usize, SlabError> {
        let _guard = self.read_guard();
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        // SAFETY: `_guard` holds the shared state/model lock for this access.
        let state = unsafe { &*self.state.get() };
        Ok(state.deferred[cpu].sheaf_pending_len())
    }

    /// Whether irq_work is queued on an explicit CPU.
    pub fn irq_work_queued_on_cpu(&self, cpu: usize) -> Result<bool, SlabError> {
        let _guard = self.read_guard();
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        // SAFETY: `_guard` keeps whole-state mutation excluded; the IRQ word
        // is atomic and the queue remains alive for this borrow.
        let state = unsafe { &*self.state.get() };
        Ok(state.deferred[cpu].irq_work_queued())
    }

    /// Interrupt-enabled state on an explicit CPU.  The atomic word can be
    /// observed while the elected delivery owner is active.
    pub fn interrupts_enabled_on_cpu(&self, cpu: usize) -> Result<bool, SlabError> {
        let _guard = self.read_guard();
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        // SAFETY: `_guard` keeps whole-state mutation excluded; the IRQ word
        // is atomic and remains alive for this borrow.
        let state = unsafe { &*self.state.get() };
        Ok(state.cpus[cpu].interrupts_enabled())
    }

    /// Preemption nesting depth on an explicit CPU.
    pub fn preempt_depth_on_cpu(&self, cpu: usize) -> Result<u32, SlabError> {
        let _guard = self.read_guard();
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        // SAFETY: `_guard` keeps whole-state mutation excluded; the counter
        // is atomic and remains alive for this borrow.
        let state = unsafe { &*self.state.get() };
        Ok(state.cpus[cpu].preempt_depth())
    }

    /// Number of sheaves awaiting delivery on the current CPU.
    pub fn sheaf_pending_len(&self) -> usize {
        let _guard = self.read_guard();
        // SAFETY: `_guard` holds the shared state/model lock for this access.
        let state = unsafe { &*self.state.get() };
        state.deferred[state.current_cpu].sheaf_pending_len()
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::lock::UNLOCKED_OWNER;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::{boxed::Box, vec};

    #[test]
    fn shared_contention_restores_only_the_attempted_level() {
        let lock = CpuLock::new();
        let cpu = CpuState::new();
        cpu.set_preempt_depth(2);
        let guard = SharedSheafLockGuard::acquire(&lock, &cpu, 0).unwrap();
        assert_eq!(cpu.preempt_depth(), 3);
        assert!(SharedSheafLockGuard::acquire(&lock, &cpu, 1).is_none());
        assert_eq!(lock.shared_owner(), 0);
        assert_eq!(cpu.preempt_depth(), 3);
        guard.unlock().unwrap();
        assert_eq!(cpu.preempt_depth(), 2);

        cpu.set_preempt_depth(u32::MAX);
        assert!(SharedSheafLockGuard::acquire(&lock, &cpu, 1).is_none());
        assert_eq!(lock.shared_owner(), UNLOCKED_OWNER);
        assert_eq!(cpu.preempt_depth(), u32::MAX);
    }

    #[test]
    fn successful_shared_unlock_releases_owner_and_preemption() {
        let lock = CpuLock::new();
        let cpu = CpuState::new();
        let guard = SharedSheafLockGuard::acquire(&lock, &cpu, 0).unwrap();
        guard.unlock().unwrap();
        assert_eq!(lock.shared_owner(), UNLOCKED_OWNER);
        assert_eq!(cpu.preempt_depth(), 0);
    }

    #[test]
    fn failed_shared_unlock_preserves_owner_and_preemption_for_recovery() {
        let lock = CpuLock::new();
        let cpu = CpuState::new();
        let mut guard = SharedSheafLockGuard::acquire(&lock, &cpu, 0).unwrap();
        guard.owner = 1;

        assert_eq!(guard.unlock(), Err(SlabError::LocalUnlockUnheld));
        assert_eq!(lock.shared_owner(), 0);
        assert_eq!(cpu.preempt_depth(), 1);

        lock.unlock_shared(0).unwrap();
        cpu.sub_preempt_depth();
        assert_eq!(lock.shared_owner(), UNLOCKED_OWNER);
        assert_eq!(cpu.preempt_depth(), 0);
    }

    #[test]
    fn failed_shared_unlock_during_unwind_preserves_owner_and_preemption() {
        let lock = CpuLock::new();
        let cpu = CpuState::new();
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut guard = SharedSheafLockGuard::acquire(&lock, &cpu, 0).unwrap();
            guard.owner = 1;
            panic!("wrong-owner unwind");
        }));

        assert!(result.is_err());
        assert_eq!(lock.shared_owner(), 0);
        assert_eq!(cpu.preempt_depth(), 1);

        lock.unlock_shared(0).unwrap();
        cpu.sub_preempt_depth();
        assert_eq!(lock.shared_owner(), UNLOCKED_OWNER);
        assert_eq!(cpu.preempt_depth(), 0);
    }

    #[test]
    fn writer_pending_drains_readers_before_new_reader_admission() {
        use std::sync::mpsc::{channel, RecvTimeoutError};
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        let lock = Arc::new(SharedLock::new());
        let main_reader = lock.read_acquire();
        let (writer_ready_tx, writer_ready_rx) = channel();
        let (writer_acquired_tx, writer_acquired_rx) = channel();
        let (release_writer_tx, release_writer_rx) = channel();
        let writer_lock = lock.clone();
        let writer = std::thread::spawn(move || {
            writer_ready_tx.send(()).unwrap();
            let _guard = writer_lock.write_acquire();
            writer_acquired_tx.send(()).unwrap();
            release_writer_rx.recv().unwrap();
        });
        writer_ready_rx.recv().unwrap();

        let deadline = Instant::now() + Duration::from_secs(1);
        while lock.state.load(Ordering::Acquire) & LOCK_PENDING == 0 {
            assert!(Instant::now() < deadline, "writer did not publish pending");
            std::thread::yield_now();
        }

        let (reader_ready_tx, reader_ready_rx) = channel();
        let (reader_acquired_tx, reader_acquired_rx) = channel();
        let reader_lock = lock.clone();
        let reader = std::thread::spawn(move || {
            reader_ready_tx.send(()).unwrap();
            let _guard = reader_lock.read_acquire();
            reader_acquired_tx.send(()).unwrap();
        });
        reader_ready_rx.recv().unwrap();
        assert!(matches!(
            reader_acquired_rx.recv_timeout(Duration::from_millis(50)),
            Err(RecvTimeoutError::Timeout)
        ));

        drop(main_reader);
        writer_acquired_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        assert!(matches!(
            reader_acquired_rx.recv_timeout(Duration::from_millis(50)),
            Err(RecvTimeoutError::Timeout)
        ));

        release_writer_tx.send(()).unwrap();
        writer.join().unwrap();
        reader_acquired_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        reader.join().unwrap();
    }

    #[test]
    #[allow(unsafe_code)]
    fn delivery_cleanup_excludes_writer_until_irq_restore() {
        fn page_window() -> buddy::PageData<'static> {
            buddy::PageData::new(0, Box::leak(vec![0u8; 16 << 20].into_boxed_slice()))
        }

        fn sparse_backing(memory: &memblock::RegionList) -> buddy::SectionTable<'static> {
            let roots = Box::leak(vec![0u64; buddy::NR_SECTION_ROOTS].into_boxed_slice());
            let memmaps = Box::leak(vec![buddy::MemmapSpan::ZERO; 64].into_boxed_slice());
            let mut alloc = |size: u64, align: u64, _min: u64| -> u64 {
                assert!(align.is_power_of_two());
                let len = usize::try_from(size.checked_add(align - 1).unwrap()).unwrap();
                let backing = Box::leak(vec![0u8; len].into_boxed_slice());
                (backing.as_mut_ptr() as u64).next_multiple_of(align)
            };
            let mut table = buddy::SectionTable::new(roots, memmaps);
            table.memblocks_present(memory, &mut alloc).unwrap();
            table.sparse_init(memory, &mut alloc).unwrap();
            table
        }

        fn model() -> buddy::BuddyObjModel<'static> {
            let mut memory = memblock::RegionList::new();
            memory.add(0, 16 << 20).unwrap();
            let spans = buddy::zone_spans(&memory, 0x1000);
            let arena = buddy::PageArena::new(sparse_backing(&memory));
            let mut model =
                buddy::BuddyObjModel::new(0x3000_0000_0000, arena, page_window(), &spans, false);
            model.memmap_init(&memory, 0x1000).unwrap();
            model
                .memmap_init_reserved_pages(&memblock::RegionList::new(), 0x1000)
                .unwrap();
            model
        }

        let shared = SharedSlub::new(crate::sheaf::SlubState::new(), model());
        shared.defer_free_on_cpu(0, 0, 0xdead).unwrap();
        {
            let _guard = shared.read_guard();
            let state = unsafe { &*shared.state.get() };
            assert!(state.deferred[0].begin_delivery());
            assert!(state.cpus[0].replace_interrupts_enabled(false));
        }

        let intervened = core::sync::atomic::AtomicBool::new(false);
        let hook = |shared: &SharedSlub<'_>| {
            // The old cleanup drops its read guard here. A writer can then
            // acquire the whole-state lock before IRQ restoration. With one
            // guard held across cleanup, this handoff remains excluded.
            if shared.lock.state.load(Ordering::Acquire) != 0 {
                return;
            }
            let _guard = shared.guard();
            let state = unsafe { &*shared.state.get() };
            intervened.store(!state.cpus[0].interrupts_enabled(), Ordering::SeqCst);
        };
        let cleanup = DeliveryCleanup {
            shared: &shared,
            cpu: 0,
            saved_irq: true,
            rearm: true,
            before_restore: Some(&hook),
        };
        drop(cleanup);

        assert!(
            !intervened.load(Ordering::SeqCst),
            "a whole-state writer entered between IRQ cleanup phases"
        );
        assert!(shared.interrupts_enabled_on_cpu(0).unwrap());
    }

    #[test]
    #[allow(unsafe_code)]
    fn delivery_entry_excludes_writer_until_irq_disable() {
        fn page_window() -> buddy::PageData<'static> {
            buddy::PageData::new(0, Box::leak(vec![0u8; 16 << 20].into_boxed_slice()))
        }

        fn sparse_backing(memory: &memblock::RegionList) -> buddy::SectionTable<'static> {
            let roots = Box::leak(vec![0u64; buddy::NR_SECTION_ROOTS].into_boxed_slice());
            let memmaps = Box::leak(vec![buddy::MemmapSpan::ZERO; 64].into_boxed_slice());
            let mut alloc = |size: u64, align: u64, _min: u64| -> u64 {
                assert!(align.is_power_of_two());
                let len = usize::try_from(size.checked_add(align - 1).unwrap()).unwrap();
                let backing = Box::leak(vec![0u8; len].into_boxed_slice());
                (backing.as_mut_ptr() as u64).next_multiple_of(align)
            };
            let mut table = buddy::SectionTable::new(roots, memmaps);
            table.memblocks_present(memory, &mut alloc).unwrap();
            table.sparse_init(memory, &mut alloc).unwrap();
            table
        }

        fn model() -> buddy::BuddyObjModel<'static> {
            let mut memory = memblock::RegionList::new();
            memory.add(0, 16 << 20).unwrap();
            let spans = buddy::zone_spans(&memory, 0x1000);
            let arena = buddy::PageArena::new(sparse_backing(&memory));
            let mut model =
                buddy::BuddyObjModel::new(0x3000_0000_0000, arena, page_window(), &spans, false);
            model.memmap_init(&memory, 0x1000).unwrap();
            model
                .memmap_init_reserved_pages(&memblock::RegionList::new(), 0x1000)
                .unwrap();
            model
        }

        let shared = SharedSlub::new(crate::sheaf::SlubState::new(), model());
        shared.defer_free_on_cpu(0, 0, 0xdead).unwrap();

        let intervened = core::sync::atomic::AtomicBool::new(false);
        let hook = |shared: &SharedSlub<'_>| {
            // The old entry drops its read guard between begin_delivery and
            // disabling interrupts. A writer can then enter and observe an
            // active delivery whose CPU still has interrupts enabled.
            if shared.lock.state.load(Ordering::Acquire) != 0 {
                return;
            }
            let _guard = shared.guard();
            let state = unsafe { &*shared.state.get() };
            intervened.store(state.cpus[0].interrupts_enabled(), Ordering::SeqCst);
        };

        let (cpu, saved_irq) = shared
            .begin_deferred_delivery(Some(0), Some(&hook))
            .unwrap()
            .expect("queued work must elect a delivery owner");
        let cleanup = DeliveryCleanup {
            shared: &shared,
            cpu,
            saved_irq,
            rearm: true,
            before_restore: None,
        };
        assert!(!shared.interrupts_enabled_on_cpu(0).unwrap());
        drop(cleanup);

        assert!(
            !intervened.load(Ordering::SeqCst),
            "a whole-state writer entered between delivery election and IRQ disable"
        );
        assert!(shared.interrupts_enabled_on_cpu(0).unwrap());
    }
}
