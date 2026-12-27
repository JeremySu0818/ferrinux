// SPDX-License-Identifier: GPL-2.0-only
//! Shared ownership for the SLUB state and its buddy model.
//!
//! Whole-state/model mutation is serialized by a read/write lock.  Explicit
//! per-CPU deferred-queue readers can share that lock; whole-state delivery
//! remains exclusive.  This is an ownership foundation, not a complete SMP
//! scheduler.

use buddy::BuddyObjModel;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::defer::{
    defer_free_on_cpu as defer_free_on_cpu_impl,
    defer_rcu_sheaf_on_cpu as defer_rcu_sheaf_on_cpu_impl, deliver_object as deliver_object_impl,
    deliver_sheaf as deliver_sheaf_impl,
};
use crate::lock::{CpuLock, CpuState};
use crate::sheaf::{
    alloc_from_pcs, SlubState, NR_POSSIBLE_CPUS, NUMA_MEM_ID, SHEAF_BOOTSTRAP, SHEAF_NONE,
};
use crate::slab::{SlabError, NUMA_NO_NODE};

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

/// A reader/writer lock for the shared state/model owner.  Readers may
/// access internally locked per-CPU queues; writers exclude every reader
/// and every other writer for whole-state/model mutation.
struct SharedLock {
    readers: AtomicUsize,
    writer: AtomicBool,
    writer_pending: AtomicBool,
}

impl SharedLock {
    const fn new() -> Self {
        Self {
            readers: AtomicUsize::new(0),
            writer: AtomicBool::new(false),
            writer_pending: AtomicBool::new(false),
        }
    }

    fn read_acquire(&self) -> ReadGuard<'_> {
        loop {
            while self.writer_pending.load(Ordering::Acquire) || self.writer.load(Ordering::Acquire)
            {
                core::hint::spin_loop();
            }
            self.readers.fetch_add(1, Ordering::Acquire);
            // A writer may have published pending after the first check.
            // Recheck before keeping the reader count; the writer waits for
            // this count to drain before starting whole-state mutation.
            if !self.writer_pending.load(Ordering::Acquire) && !self.writer.load(Ordering::Acquire)
            {
                return ReadGuard { lock: self };
            }
            self.readers.fetch_sub(1, Ordering::Release);
        }
    }

    fn write_acquire(&self) -> SharedGuard<'_> {
        // Elect one writer.  Pending also stops new readers from arriving
        // while existing readers drain, preventing writer starvation.
        while self
            .writer_pending
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            core::hint::spin_loop();
        }
        while self.readers.load(Ordering::Acquire) != 0 || self.writer.load(Ordering::Acquire) {
            core::hint::spin_loop();
        }
        // Publish the writer before clearing pending so a new reader can
        // never slip between the two stores.
        self.writer.store(true, Ordering::Release);
        self.writer_pending.store(false, Ordering::Release);
        SharedGuard { lock: self }
    }
}

struct SharedGuard<'a> {
    lock: &'a SharedLock,
}

impl Drop for SharedGuard<'_> {
    fn drop(&mut self) {
        self.lock.writer.store(false, Ordering::Release);
    }
}

struct ReadGuard<'a> {
    lock: &'a SharedLock,
}

impl Drop for ReadGuard<'_> {
    fn drop(&mut self) {
        self.lock.readers.fetch_sub(1, Ordering::Release);
    }
}

/// Owns one shared per-(cache, CPU) sheaf lock and its preemption bracket.
/// Normal exits use `unlock` so an unlock error is not hidden; unwinding uses
/// `Drop` to make a best-effort cleanup while the original panic is retained.
struct SharedSheafLockGuard<'a> {
    lock: &'a CpuLock,
    cpu: &'a CpuState,
    owner: usize,
    active: bool,
}

impl<'a> SharedSheafLockGuard<'a> {
    fn acquire(lock: &'a CpuLock, cpu: &'a CpuState, owner: usize) -> Option<Self> {
        if !lock.trylock_shared(owner) {
            return None;
        }
        cpu.add_preempt_depth();
        Some(Self {
            lock,
            cpu,
            owner,
            active: true,
        })
    }

    fn unlock(mut self) -> Result<(), SlabError> {
        self.active = false;
        let result = self.lock.unlock_shared(self.owner);
        self.cpu.sub_preempt_depth();
        result
    }
}

impl Drop for SharedSheafLockGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            let _ = self.lock.unlock_shared(self.owner);
            self.cpu.sub_preempt_depth();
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
}

#[allow(unsafe_code)]
impl Drop for DeliveryCleanup<'_, '_> {
    fn drop(&mut self) {
        {
            let _guard = self.shared.read_guard();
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
        // Restore the atomic per-CPU IRQ word and release the delivery owner
        // in one read-guard scope.  The active owner prevents a new election
        // between those two operations; whole-state/model mutation remains
        // separately write-guarded.
        {
            let _guard = self.shared.read_guard();
            // SAFETY: `_guard` excludes whole-state mutation while the active
            // owner restores IRQ state and is then released.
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
                    &*core::ptr::addr_of!((*state_ptr).cache_sheaves[cache_id as usize].percpu[cpu])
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

    /// Observe one per-CPU main/spare pair under its shared lock owner.
    pub fn percpu_sheaves_on_cpu(
        &self,
        cache_id: u32,
        cpu: usize,
    ) -> Result<(u32, u32), SlabError> {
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
            &*core::ptr::addr_of!((*state_ptr).cache_sheaves[cache_id as usize].percpu[cpu])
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
            &*core::ptr::addr_of!((*state_ptr).cache_sheaves[cache_id as usize].percpu[cpu])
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
    pub fn defer_rcu_sheaf(&self, cache_id: u32, sheaf_id: u32) -> Result<bool, SlabError> {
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
        sheaf_id: u32,
    ) -> Result<bool, SlabError> {
        let _guard = self.read_guard();
        // SAFETY: `_guard` keeps whole-state mutation excluded; the queue's
        // own lock protects its mutable state and IRQ work is atomic.
        defer_rcu_sheaf_on_cpu_impl(unsafe { &*self.state.get() }, cpu, cache_id, sheaf_id)
    }

    /// Drain one explicit CPU's deferred work while allowing producers to
    /// enqueue between entries.  Queue operations use the read guard;
    /// whole-state/model mutations use the write guard for one entry only.
    fn run_deferred_work_shared(
        &self,
        cpu: Option<usize>,
        _zonelist: &[usize],
    ) -> Result<(usize, usize), SlabError> {
        let cpu = {
            let _guard = self.read_guard();
            // SAFETY: `_guard` excludes whole-state mutation; delivery
            // election and queue access use the queue's own lock/atomic work.
            let state = unsafe { &*self.state.get() };
            let cpu = match cpu {
                Some(cpu) => cpu,
                None => state.current_cpu,
            };
            if cpu >= NR_POSSIBLE_CPUS {
                return Err(SlabError::CpuOutOfRange(cpu));
            }
            if !state.deferred[cpu].begin_delivery() {
                return Ok((0, 0));
            }
            cpu
        };
        let saved_irq = {
            let _guard = self.read_guard();
            // SAFETY: the elected delivery owner performs the atomic IRQ
            // transition; other readers cannot elect a second delivery.
            let state = unsafe { &*self.state.get() };
            state.cpus[cpu].replace_interrupts_enabled(false)
        };
        let mut cleanup = DeliveryCleanup {
            shared: self,
            cpu,
            saved_irq,
            rearm: true,
        };
        {
            let _guard = self.read_guard();
            // SAFETY: `_guard` excludes whole-state mutation while the owned
            // delivery batch is detached.
            let state = unsafe { &*self.state.get() };
            state.deferred[cpu].begin_object_batch();
        }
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
                let Some((cache_id, object)) = entry else {
                    break;
                };
                {
                    let _guard = self.guard();
                    // SAFETY: `_guard` grants exclusive state/model access
                    // for this single production free operation.
                    let state = unsafe { &mut *self.state.get() };
                    let model = unsafe { &mut *self.model.get() };
                    deliver_object_impl(state, model, cache_id, object)?;
                }
                {
                    let _guard = self.read_guard();
                    // SAFETY: `_guard` excludes whole-state mutation while
                    // the completed entry is retired from the owned batch.
                    let state = unsafe { &*self.state.get() };
                    state.deferred[cpu].finish_object_delivery();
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
                    // SAFETY: `_guard` grants exclusive state access for the
                    // single RCU enqueue operation.
                    let state = unsafe { &mut *self.state.get() };
                    deliver_sheaf_impl(state, cache_id, sheaf_id)?;
                }
                {
                    let _guard = self.read_guard();
                    // SAFETY: `_guard` excludes whole-state mutation while
                    // the successful RCU hand-off is completed.
                    let state = unsafe { &*self.state.get() };
                    state.deferred[cpu].finish_sheaf_delivery();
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
