// SPDX-License-Identifier: GPL-2.0-only
//! Serialized shared ownership for the SLUB state and its buddy model.
//!
//! This is an ownership foundation, not an SMP scheduler.  Every production
//! operation is serialized by `lock`; per-CPU parallel execution remains a
//! separate migration obligation.

use buddy::BuddyObjModel;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::defer::{
    defer_free as defer_free_impl, defer_free_on_cpu as defer_free_on_cpu_impl,
    defer_rcu_sheaf as defer_rcu_sheaf_impl, defer_rcu_sheaf_on_cpu as defer_rcu_sheaf_on_cpu_impl,
    run_deferred_work_on_cpu as run_deferred_work_on_cpu_impl,
};
use crate::sheaf::{SlubState, NR_POSSIBLE_CPUS};
use crate::slab::SlabError;

/// A shared owner for one `SlubState` and one buddy model.
///
/// The lock covers both objects for the whole production call.  No reference
/// into either object escapes a method, and error returns leave both objects
/// owned by this wrapper for retry or teardown.
pub struct SharedSlub<'a> {
    state: UnsafeCell<SlubState>,
    model: UnsafeCell<BuddyObjModel<'a>>,
    lock: AtomicBool,
}

// SAFETY: `state` and `model` are accessed only while `lock` is held by
// `guard`.  Methods return owned values and never expose references into
// either object.  The lock therefore prevents aliasing mutable state/model
// accesses, including on error and unwind paths.
#[allow(unsafe_code)]
unsafe impl Sync for SharedSlub<'_> {}

struct SharedGuard<'a, 'b> {
    shared: &'a SharedSlub<'b>,
}

impl Drop for SharedGuard<'_, '_> {
    fn drop(&mut self) {
        self.shared.lock.store(false, Ordering::Release);
    }
}

#[allow(unsafe_code)]
impl<'a> SharedSlub<'a> {
    pub fn new(state: SlubState, model: BuddyObjModel<'a>) -> Self {
        Self {
            state: UnsafeCell::new(state),
            model: UnsafeCell::new(model),
            lock: AtomicBool::new(false),
        }
    }

    fn guard(&self) -> SharedGuard<'_, 'a> {
        while self
            .lock
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
        SharedGuard { shared: self }
    }

    /// Queue an object through the unchanged production defer operation.
    pub fn defer_free(&self, cache_id: u32, object: u64) -> Result<bool, SlabError> {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the shared state/model lock for this call.
        defer_free_impl(unsafe { &mut *self.state.get() }, cache_id, object)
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
        let _guard = self.guard();
        // SAFETY: `_guard` holds the shared state/model lock for this call.
        defer_free_on_cpu_impl(unsafe { &mut *self.state.get() }, cpu, cache_id, object)
    }

    /// Queue a sheaf through the unchanged production defer operation.
    pub fn defer_rcu_sheaf(&self, cache_id: u32, sheaf_id: u32) -> Result<bool, SlabError> {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the shared state/model lock for this call.
        defer_rcu_sheaf_impl(unsafe { &mut *self.state.get() }, cache_id, sheaf_id)
    }

    /// Queue a sheaf on an explicit CPU without changing `current_cpu`.
    pub fn defer_rcu_sheaf_on_cpu(
        &self,
        cpu: usize,
        cache_id: u32,
        sheaf_id: u32,
    ) -> Result<bool, SlabError> {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the shared state/model lock for this call.
        defer_rcu_sheaf_on_cpu_impl(unsafe { &mut *self.state.get() }, cpu, cache_id, sheaf_id)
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
        let _guard = self.guard();
        // SAFETY: `_guard` holds the shared state/model lock for this access.
        let state = unsafe { &*self.state.get() };
        state.deferred[state.current_cpu].pending_len()
    }

    /// Number of objects awaiting delivery on an explicit CPU.
    pub fn pending_len_on_cpu(&self, cpu: usize) -> Result<usize, SlabError> {
        let _guard = self.guard();
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        // SAFETY: `_guard` holds the shared state/model lock for this access.
        let state = unsafe { &*self.state.get() };
        Ok(state.deferred[cpu].pending_len())
    }

    /// Number of sheaves awaiting delivery on an explicit CPU.
    pub fn sheaf_pending_len_on_cpu(&self, cpu: usize) -> Result<usize, SlabError> {
        let _guard = self.guard();
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        // SAFETY: `_guard` holds the shared state/model lock for this access.
        let state = unsafe { &*self.state.get() };
        Ok(state.deferred[cpu].sheaf_pending_len())
    }

    /// Number of sheaves awaiting delivery on the current CPU.
    pub fn sheaf_pending_len(&self) -> usize {
        let _guard = self.guard();
        // SAFETY: `_guard` holds the shared state/model lock for this access.
        let state = unsafe { &*self.state.get() };
        state.deferred[state.current_cpu].sheaf_pending_len()
    }
}
