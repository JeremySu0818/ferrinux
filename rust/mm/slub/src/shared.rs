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
    defer_rcu_sheaf_on_cpu as defer_rcu_sheaf_on_cpu_impl,
    run_deferred_work_on_cpu as run_deferred_work_on_cpu_impl,
};
use crate::sheaf::{SlubState, NR_POSSIBLE_CPUS};
use crate::slab::SlabError;

/// A shared owner for one `SlubState` and one buddy model.
///
/// Whole-state/model mutation uses the write guard; explicit per-CPU queue
/// readers use the read guard and `DeferredWork`'s internal lock.  No
/// reference into either object escapes a method, and error returns leave
/// both objects owned by this wrapper for retry or teardown.
pub struct SharedSlub<'a> {
    state: UnsafeCell<SlubState>,
    model: UnsafeCell<BuddyObjModel<'a>>,
    lock: SharedLock,
}

// SAFETY: `state` and `model` are mutably accessed only under the write
// guard.  The read guard only accesses deferred queues, atomic
// preemption/IRQ state, and `current_cpu` while whole-state mutation is
// excluded, and no reference into either object escapes.  Writer exclusion
// and reader counts prevent aliasing with whole-state mutation, including
// on error and unwind paths.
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

#[allow(unsafe_code)]
impl<'a> SharedSlub<'a> {
    pub fn new(state: SlubState, model: BuddyObjModel<'a>) -> Self {
        Self {
            state: UnsafeCell::new(state),
            model: UnsafeCell::new(model),
            lock: SharedLock::new(),
        }
    }

    fn guard(&self) -> SharedGuard<'_> {
        self.lock.write_acquire()
    }

    fn read_guard(&self) -> ReadGuard<'_> {
        self.lock.read_acquire()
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

    /// Deliver deferred work through the unchanged production drain operation.
    pub fn run_deferred_work(&self, zonelist: &[usize]) -> Result<(usize, usize), SlabError> {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the shared state/model lock for this access.
        let cpu = unsafe { &*self.state.get() }.current_cpu;
        // SAFETY: `_guard` still holds the shared state/model lock for the call.
        run_deferred_work_on_cpu_impl(
            unsafe { &mut *self.state.get() },
            unsafe { &mut *self.model.get() },
            cpu,
            zonelist,
        )
    }

    /// Deliver deferred work on an explicit CPU through the production
    /// drain operation.  The context guard restores the previous CPU on
    /// every exit while the shared state/model lock remains held.
    pub fn run_deferred_work_on_cpu(
        &self,
        cpu: usize,
        zonelist: &[usize],
    ) -> Result<(usize, usize), SlabError> {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the shared state/model lock for this call.
        run_deferred_work_on_cpu_impl(
            unsafe { &mut *self.state.get() },
            unsafe { &mut *self.model.get() },
            cpu,
            zonelist,
        )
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
