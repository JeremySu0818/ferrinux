// SPDX-License-Identifier: GPL-2.0-only
#![allow(unsafe_code)]
//! The all-sheaves flush family (mm/slub.c:3048-3093):
//! `pcs_flush_all` and `__pcs_flush_all_cpu` — plus the
//! `CPUHP_SLUB_DEAD` drivers `slub_cpu_setup` and
//! `slub_cpu_dead` (mm/slub.c:4206-4266, registered at
//! :8796-8797).
//!
//! `pcs_flush_all` (the `flush_cpu_sheaves` work handler,
//! slub.c:4055-4064) takes the `cpu_sheaves` lock, detaches
//! `pcs->spare` and `pcs->rcu_free`, unlocks, flushes the
//! spare to the slabs directly (skipping the barn) and frees
//! its memory, defers the `rcu_free` sheaf through
//! `call_rcu(rcu_free_sheaf_nobarn)`, then flushes the main
//! sheaf. `__pcs_flush_all_cpu` (the `slub_cpu_dead`
//! hot-remove teardown, slub.c:4255-4266) does the same for
//! a dead CPU without the lock: main and spare are flushed,
//! the spare is freed and cleared, and `rcu_free` is
//! deferred and cleared.
//!
//! The `flush_all_cpus_locked` driver uses the real per-CPU
//! `WorkqueueState` queue/flush split: its first loop publishes work,
//! and its second loop waits for each selected item before returning.
//! The module also hosts `has_pcs_used`, the online-CPU drain drivers
//! `flush_all_cpus_locked`/`flush_all`, the rcu-sheaf barrier
//! family `flush_rcu_sheaf`/`flush_rcu_sheaves_on_cache`/
//! `deferred_work_barrier`/`flush_all_rcu_sheaves`, and the
//! memory-offline sweep `slab_mem_going_offline_callback`. The
//! cpu-hotplug side: [`slub_cpu_dead`] is the raw `CPUHP_SLUB_DEAD`
//! teardown callback driving `__pcs_flush_all_cpu` across the cache
//! registry.  [`crate::cpuhp`] owns fixed-state registration and the
//! serialized offline dispatch; init_chain step 13 installs the real
//! callback adapters.  The `cache_has_sheaves` gate (`sheaf_capacity != 0`)
//! is applied at entry, as in the upstream callers.  A failed spare flush
//! or a rejected `rcu_free` handoff returns the detached sheaves to their
//! pcs slots (the retention rule, see [`crate::rcu`]).

use buddy::BuddyObjModel;
use core::{
    cell::Cell,
    ffi::c_void,
    marker::PhantomData,
    mem::MaybeUninit,
    pin::Pin,
    sync::atomic::{AtomicBool, Ordering},
};
use workqueue::{Work, WorkqueueError, WorkqueueState};

pub use crate::cpuhp::cpuhp_offline;

use crate::free::sheaf_flush_main;
use crate::rcu::RcuKind;
use crate::sheaf::{
    cache_snapshot, free_empty_sheaf, sheaf_flush_unused, SlubState, NR_POSSIBLE_CPUS, SHEAF_NONE,
};
use crate::slab::SlabError;

/// `pcs_flush_all(s)` (slub.c:3048-3073): detach and flush
/// every sheaf of the CURRENT cpu for the cache.
/// Returns `Ok(())` without work for a capacity-0 cache
/// (`!cache_has_sheaves`).
pub fn pcs_flush_all(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
) -> Result<(), SlabError> {
    let s = cache_snapshot(state, cache_id)?;
    if s.sheaf_capacity == 0 {
        return Ok(());
    }
    // `local_lock` + the spare/rcu_free detach.
    state.sheaf_lock(cache_id)?;
    let (spare, rcu_free) = {
        let pcs = &mut state.cache_sheaves[cache_id as usize].percpu[state.current_cpu];
        let spare = pcs.spare;
        let rcu_free = pcs.rcu_free;
        pcs.spare = SHEAF_NONE;
        pcs.rcu_free = SHEAF_NONE;
        (spare, rcu_free)
    };
    state.sheaf_unlock(cache_id)?;
    // The spare flushes to the slabs directly (skipping the
    // barn), then its memory is freed.
    if spare != SHEAF_NONE {
        let reclaimed = sheaf_flush_unused(state, model, cache_id, spare)
            .and_then(|()| free_empty_sheaf(state, model, zonelist, spare));
        if let Err(e) = reclaimed {
            // Upstream has no failure branch here (the flush and
            // the free are void). The detached sheaves were not
            // reclaimed, so both return to their pcs slots
            // before the error propagates — dropping them would
            // lose the pending objects and the rcu_free deferral.
            let pcs = &mut state.cache_sheaves[cache_id as usize].percpu[state.current_cpu];
            pcs.spare = spare;
            pcs.rcu_free = rcu_free;
            return Err(e);
        }
    }
    // The rcu_free sheaf defers through RCU (nobarn).
    if rcu_free != SHEAF_NONE {
        if let Err(e) = state.rcu.call_rcu(RcuKind::SheafNoBarn(rcu_free, cache_id)) {
            // The bounded queue rejected the handoff (the spare
            // flush can nest `free_slab_deferred` enqueues): the
            // sheaf was never enqueued, so the slot keeps owning
            // it (the retention rule, `rcu::flush_rcu_free`).
            state.cache_sheaves[cache_id as usize].percpu[state.current_cpu].rcu_free = rcu_free;
            return Err(e);
        }
    }
    sheaf_flush_main(state, model, cache_id)
}

/// `__pcs_flush_all_cpu(s, cpu)` (slub.c:3075-3093): flush
/// every sheaf of a dead CPU. No lock is taken (the CPU is
/// not executing). The main sheaf is flushed but its id is
/// retained (upstream leaves `pcs->main` pointing at the
/// now-empty sheaf); spare and `rcu_free` are cleared.
pub fn __pcs_flush_all_cpu(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    cpu: usize,
) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    let s = cache_snapshot(state, cache_id)?;
    if s.sheaf_capacity == 0 {
        return Ok(());
    }
    let main = state.cache_sheaves[cache_id as usize].percpu[cpu].main;
    if main != SHEAF_NONE {
        sheaf_flush_unused(state, model, cache_id, main)?;
    }
    let spare = state.cache_sheaves[cache_id as usize].percpu[cpu].spare;
    if spare != SHEAF_NONE {
        sheaf_flush_unused(state, model, cache_id, spare)?;
        free_empty_sheaf(state, model, zonelist, spare)?;
        state.cache_sheaves[cache_id as usize].percpu[cpu].spare = SHEAF_NONE;
    }
    let rcu_free = state.cache_sheaves[cache_id as usize].percpu[cpu].rcu_free;
    if rcu_free != SHEAF_NONE {
        state
            .rcu
            .call_rcu(RcuKind::SheafNoBarn(rcu_free, cache_id))?;
        state.cache_sheaves[cache_id as usize].percpu[cpu].rcu_free = SHEAF_NONE;
    }
    Ok(())
}

/// `struct slub_flush_work` (slub.c:514-517): the per-CPU flush
/// work slot. The C field order is part of the mirror: `work` is
/// first, followed by `s` and `skip`. `s` is the cache the current
/// flush work targets ([`crate::init_chain::CACHE_NONE`] ≙ the
/// zero-init NULL), and `skip` is the `has_pcs_used` decision
/// [`flush_all_cpus_locked`] writes before the queue loop.
#[repr(C)]
#[derive(Debug)]
pub struct SlubFlushWork {
    pub work: Work,
    pub s: u32,
    pub skip: bool,
}

impl SlubFlushWork {
    /// The zero-initialized static slot.
    pub const fn new() -> Self {
        Self {
            work: Work::new(),
            s: crate::init_chain::CACHE_NONE,
            skip: false,
        }
    }
}

impl Default for SlubFlushWork {
    fn default() -> Self {
        Self::new()
    }
}

/// Model-only callback operands for one embedded work item. These are
/// deliberately outside `SlubFlushWork`: the upstream C structure has
/// no Rust model pointers. The enclosing slot keeps the C layout
/// prefix unchanged while giving the worker a stable, per-CPU context.
#[derive(Clone, Copy, Debug)]
struct FlushCallbackContext {
    // Addresses are stored as integers so the C-visible per-CPU array
    // does not change `SlubState`'s auto traits. They are reconstructed
    // only while the owning batch's exclusive borrows are active.
    state: usize,
    model: usize,
    zonelist: usize,
    zonelist_len: usize,
    cpu: usize,
    error: usize,
}

impl FlushCallbackContext {
    const fn null() -> Self {
        Self {
            state: 0,
            model: 0,
            zonelist: 0,
            zonelist_len: 0,
            cpu: 0,
            error: 0,
        }
    }
}

/// The per-CPU array element. `slot` remains the first field so a
/// `work_struct *` can be recovered with `container_of` exactly as in
/// the pin; the private context follows the C-compatible prefix.
#[repr(C)]
#[derive(Debug)]
pub struct SlubFlushWorkSlot {
    pub slot: SlubFlushWork,
    context: FlushCallbackContext,
}

impl SlubFlushWorkSlot {
    pub const fn new() -> Self {
        Self {
            slot: SlubFlushWork::new(),
            context: FlushCallbackContext::null(),
        }
    }
}

impl Default for SlubFlushWorkSlot {
    fn default() -> Self {
        Self::new()
    }
}

impl core::ops::Deref for SlubFlushWorkSlot {
    type Target = SlubFlushWork;

    fn deref(&self) -> &Self::Target {
        &self.slot
    }
}

impl core::ops::DerefMut for SlubFlushWorkSlot {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.slot
    }
}

const _: () = assert!(core::mem::offset_of!(SlubFlushWork, work) == 0);
const _: () = assert!(core::mem::offset_of!(SlubFlushWorkSlot, slot) == 0);

/// `has_pcs_used(cpu, s)` (slub.c:4048-4055): the drain gate —
/// false when the cache has no sheaves; else true when the CPU's
/// pcs owns anything: a spare, an `rcu_free`, or a NON-EMPTY main
/// sheaf (`pcs->main->size` — the object count, not the sheaf
/// identity). Every sheaves cache is bootstrapped on every possible
/// CPU (a NULL/absent main is unreachable; the guard reads it as
/// unused).
pub fn has_pcs_used(state: &SlubState, cache_id: u32, cpu: usize) -> bool {
    if cpu >= NR_POSSIBLE_CPUS {
        return false;
    }
    let Ok(s) = cache_snapshot(state, cache_id) else {
        return false;
    };
    if s.sheaf_capacity == 0 {
        return false;
    }
    let pcs = &state.cache_sheaves[cache_id as usize].percpu[cpu];
    pcs.spare != SHEAF_NONE
        || pcs.rcu_free != SHEAF_NONE
        || state.sheaf_pool.get(pcs.main).is_ok_and(|sh| sh.size != 0)
}

// ---------------------------------------------------------------------------
// The real flushwq queue/flush driver
// ---------------------------------------------------------------------------

/// The work item selected for a per-CPU flush batch.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FlushHandler {
    Sheaves,
    RcuSheaves,
}

impl FlushHandler {
    fn func_addr(self) -> u64 {
        match self {
            Self::Sheaves => flush_cpu_sheaves_work as *const () as u64,
            Self::RcuSheaves => flush_rcu_sheaf_work as *const () as u64,
        }
    }
}

/// The process-global `flushwq` object. Its storage is static in this
/// model, just like the C global pointer's target; queue links are
/// initialized only after the object reaches this fixed address.
static mut FLUSH_WQ: MaybeUninit<WorkqueueState<NR_POSSIBLE_CPUS>> = MaybeUninit::uninit();
static FLUSH_WQ_READY: AtomicBool = AtomicBool::new(false);
static FLUSH_LOCK: AtomicBool = AtomicBool::new(false);

/// The model's `flush_lock` mutex. The serialized scheduler spins for
/// the lock rather than inventing a second flush batch; a batch holds
/// it across both upstream loops, exactly as `flush_all_cpus_locked`
/// does across `flush_lock`.
struct FlushLockGuard;

impl FlushLockGuard {
    fn acquire() -> Self {
        while FLUSH_LOCK
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
        Self
    }
}

impl Drop for FlushLockGuard {
    fn drop(&mut self) {
        FLUSH_LOCK.store(false, Ordering::Release);
    }
}

fn flush_wq() -> &'static WorkqueueState<NR_POSSIBLE_CPUS> {
    // SAFETY: the static object has a fixed address and is initialized
    // before publication. All access is serialized by `FLUSH_LOCK`.
    unsafe { &*core::ptr::addr_of!(FLUSH_WQ).cast::<WorkqueueState<NR_POSSIBLE_CPUS>>() }
}

fn ensure_flush_wq() -> &'static WorkqueueState<NR_POSSIBLE_CPUS> {
    if !FLUSH_WQ_READY.load(Ordering::Acquire) {
        let queue_ptr =
            core::ptr::addr_of_mut!(FLUSH_WQ).cast::<WorkqueueState<NR_POSSIBLE_CPUS>>();
        // SAFETY: `FLUSH_WQ` is uninitialized static storage at a stable
        // address. The lock makes initialization single-threaded, and
        // `init_pinned` establishes the intrusive self-links there.
        unsafe {
            queue_ptr.write(WorkqueueState::new_percpu(
                b"slub_flushwq",
                workqueue::WQ_PERCPU | workqueue::WQ_MEM_RECLAIM,
            ));
            Pin::new_unchecked(&*queue_ptr).init_pinned();
        }
        FLUSH_WQ_READY.store(true, Ordering::Release);
    }
    flush_wq()
}

/// `kmem_cache_init_late` (slub.c:8805-8813): publish the named
/// per-CPU `slub_flushwq`. The model's object is statically backed, so
/// this initialization is infallible; the dynamic allocation failure
/// leg remains a recorded model gap rather than a fake allocation.
pub fn kmem_cache_init_late() {
    let _lock = FlushLockGuard::acquire();
    ensure_flush_wq();
}

/// A scoped two-loop flush batch. Construction is unsafe because the
/// workqueue retains raw pointers to the embedded per-CPU work items;
/// the caller must keep the borrowed objects alive and stationary until
/// this batch is flushed or cleaned up. The safe high-level drivers
/// below keep the batch private and always run the second loop.
pub struct FlushBatch<'s, 'm, 'a, 'z> {
    state: *mut SlubState,
    model: *mut c_void,
    handler: FlushHandler,
    online: [bool; NR_POSSIBLE_CPUS],
    queued: [bool; NR_POSSIBLE_CPUS],
    callback_error: Cell<Option<SlabError>>,
    finished: bool,
    _borrow: PhantomData<(&'s mut SlubState, &'m mut BuddyObjModel<'a>, &'z [usize])>,
    _lock: FlushLockGuard,
}

impl<'s, 'm, 'a, 'z> FlushBatch<'s, 'm, 'a, 'z> {
    unsafe fn queue(
        state: &'s mut SlubState,
        model: Option<&'m mut BuddyObjModel<'a>>,
        zonelist: Option<&'z [usize]>,
        cache_id: u32,
        handler: FlushHandler,
    ) -> Result<Self, SlabError> {
        let lock = FlushLockGuard::acquire();
        let wq = ensure_flush_wq();
        // Resolve every safe read before publishing raw pointers. After
        // this point the original `state`, `model`, and `zonelist`
        // references are not used; all queue-loop accesses go through
        // the raw state pointer so no reference retag invalidates it.
        let online: [bool; NR_POSSIBLE_CPUS] = core::array::from_fn(|cpu| state.cpu_online[cpu]);
        let used: [bool; NR_POSSIBLE_CPUS] =
            core::array::from_fn(|cpu| has_pcs_used(state, cache_id, cpu));
        let (model_ptr, zonelist_ptr, zonelist_len) = match (model, zonelist) {
            (Some(model), Some(zonelist)) => (
                core::ptr::from_mut(model).cast::<c_void>(),
                zonelist.as_ptr(),
                zonelist.len(),
            ),
            (None, None) => (core::ptr::null_mut(), core::ptr::null(), 0),
            _ => panic!("flush batch model and zonelist must be supplied together"),
        };
        let state_ptr = core::ptr::from_mut(state);
        let mut batch = Self {
            state: state_ptr,
            model: model_ptr,
            handler,
            online,
            queued: [false; NR_POSSIBLE_CPUS],
            callback_error: Cell::new(None),
            finished: false,
            _borrow: PhantomData,
            _lock: lock,
        };

        // First upstream loop: publish each selected work item, but do
        // not run its handler. In particular, no current_cpu switch or
        // pcs_flush_all call belongs in this loop.
        for cpu in 0..NR_POSSIBLE_CPUS {
            if !online[cpu] {
                continue;
            }
            if handler == FlushHandler::Sheaves && !used[cpu] {
                unsafe { (*state_ptr).slub_flush[cpu].slot.skip = true };
                continue;
            }
            let work_ptr = unsafe {
                if (*state_ptr).slub_flush[cpu].slot.work.work_pending() {
                    return Err(WorkqueueError::AlreadyLinked.into());
                }
                (*state_ptr).slub_flush[cpu]
                    .slot
                    .work
                    .init_work(handler.func_addr());
                if handler == FlushHandler::Sheaves {
                    (*state_ptr).slub_flush[cpu].slot.skip = false;
                }
                (*state_ptr).slub_flush[cpu].slot.s = cache_id;
                (*state_ptr).slub_flush[cpu].context = FlushCallbackContext {
                    state: state_ptr.expose_provenance(),
                    model: model_ptr.expose_provenance(),
                    zonelist: zonelist_ptr.expose_provenance(),
                    zonelist_len,
                    cpu,
                    error: 0,
                };
                core::ptr::addr_of_mut!((*state_ptr).slub_flush[cpu].slot.work)
            };
            // Include this CPU in cleanup even if a model queue error
            // occurs after partial publication. queue_work_on's boolean
            // is deliberately ignored, as in the C caller; a false
            // result still leaves flush_work to observe pending work.
            batch.queued[cpu] = true;
            let _ = unsafe { wq.queue_work_on(cpu, work_ptr) }?;
        }
        Ok(batch)
    }

    /// Read the paused state through the batch's exclusive borrow.
    /// This is useful to the scheduler-driven regression without
    /// weakening the borrow that keeps the embedded work alive.
    pub fn state(&self) -> &SlubState {
        // SAFETY: the batch holds the exclusive state borrow and no
        // worker is running while the batch is paused. `flush` consumes
        // the batch, so no such reference can survive callback execution.
        unsafe { &*self.state }
    }

    /// Read the paused buddy model through the batch's exclusive borrow.
    pub fn model(&self) -> &BuddyObjModel<'a> {
        // SAFETY: same scoped-borrow argument as `state`; the pointer
        // was produced from the `BuddyObjModel<'a>` accepted by queue.
        unsafe { &*self.model.cast::<BuddyObjModel<'a>>() }
    }

    /// Whether this CPU's work was published in the first loop.
    pub fn queued(&self, cpu: usize) -> bool {
        self.queued[cpu]
    }

    /// Second upstream loop: wait for every selected work item before
    /// returning. The workqueue, not this driver, invokes the handler.
    pub fn flush(self) -> Result<(), SlabError> {
        self.flush_with_observer(|_, _| {})
    }

    /// Second upstream loop with an observation immediately before each
    /// pending `flush_work`. The observer runs after earlier handlers have
    /// finished, matching the C harness's per-work entry witness and making
    /// cross-CPU ordering visible instead of precomputing all witnesses.
    pub fn flush_with_observer(
        mut self,
        mut observer: impl FnMut(&SlubState, usize),
    ) -> Result<(), SlabError> {
        for cpu in 0..NR_POSSIBLE_CPUS {
            if !self.online[cpu] {
                continue;
            }
            let skip = unsafe { (*self.state).slub_flush[cpu].slot.skip };
            if self.handler == FlushHandler::Sheaves && skip {
                continue;
            }
            self.callback_error.set(None);
            let work_ptr = unsafe {
                (*self.state).slub_flush[cpu].context.error =
                    core::ptr::addr_of_mut!(self.callback_error).expose_provenance();
                core::ptr::addr_of_mut!((*self.state).slub_flush[cpu].slot.work)
            };
            if unsafe { &*work_ptr }.work_pending() {
                // SAFETY: the batch holds the exclusive state borrow and
                // no worker is executing at this observer point. The
                // shared reference is limited to the observer call.
                observer(unsafe { &*self.state }, cpu);
            }
            let result = unsafe { flush_wq().flush_work(work_ptr) };
            if let Some(error) = self.callback_error.get() {
                return Err(error);
            }
            result?;
        }
        self.finished = true;
        Ok(())
    }

    /// Cancel and drain any model work left by an interrupted batch.
    /// This is model cleanup for errors which C cannot produce; it does
    /// not weaken the normal flush gate or hide a cleanup failure.
    fn cleanup_pending(&mut self) -> Result<(), WorkqueueError> {
        let mut first_error = None;
        if FLUSH_WQ_READY.load(Ordering::Acquire) {
            for cpu in 0..NR_POSSIBLE_CPUS {
                if !self.queued[cpu] {
                    continue;
                }
                let work_ptr =
                    unsafe { core::ptr::addr_of_mut!((*self.state).slub_flush[cpu].slot.work) };
                if let Err(error) = unsafe { flush_wq().cancel_work_sync(work_ptr) } {
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
            }
            // A failed flush can leave its barrier behind. Keep the
            // callback context alive while draining that residual work.
            for cpu in 0..NR_POSSIBLE_CPUS {
                if self.queued[cpu] {
                    if let Err(error) = flush_wq().worker_run(cpu) {
                        if first_error.is_none() {
                            first_error = Some(error);
                        }
                    }
                }
            }
        }
        first_error.map_or(Ok(()), Err)
    }
}

impl Drop for FlushBatch<'_, '_, '_, '_> {
    fn drop(&mut self) {
        if !self.finished {
            if let Err(error) = self.cleanup_pending() {
                panic!("SLUB flush cleanup failed: {:?}", error);
            }
        }
        // No queued work may retain these operands after the batch.
        // The C-visible s/skip/work fields are intentionally retained.
        unsafe {
            for cpu in 0..NR_POSSIBLE_CPUS {
                (*self.state).slub_flush[cpu].context = FlushCallbackContext::null();
            }
        }
    }
}

/// Scheduler-entry form of the first loop, for tests and for a real
/// scheduler integration which needs to pause workers between the two
/// upstream loops. The caller must keep `state`, `model`, and
/// `zonelist` alive and stationary, must not forget the batch with
/// queued work, and must flush or cleanly drop it before releasing
/// those borrows. The high-level safe drivers use the same operation
/// without exposing this unsafe boundary.
///
/// # Safety
/// The batch's raw work pointers require stationary, live per-CPU
/// storage until every queued item has completed or been cancelled.
/// No other flush batch may be forgotten, and no worker may be driven
/// outside this batch while it is paused.
pub unsafe fn queue_flush_all_cpus_locked<'s, 'm, 'a, 'z>(
    state: &'s mut SlubState,
    model: &'m mut BuddyObjModel<'a>,
    zonelist: &'z [usize],
    cache_id: u32,
) -> Result<FlushBatch<'s, 'm, 'a, 'z>, SlabError> {
    unsafe {
        FlushBatch::queue(
            state,
            Some(model),
            Some(zonelist),
            cache_id,
            FlushHandler::Sheaves,
        )
    }
}

/// `flush_cpu_sheaves(w)` (slub.c:4064-4073): the workqueue handler —
/// the `cache_has_sheaves` gate plus `pcs_flush_all` on the CURRENT
/// cpu. The callback trampoline switches [`SlubState::current_cpu`]
/// to the work's target cpu only while this handler runs.
/// `pcs_flush_all`'s capacity-0 early return is the gate.
fn flush_cpu_sheaves(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
) -> Result<(), SlabError> {
    pcs_flush_all(state, model, zonelist, cache_id)
}

/// `flush_all_cpus_locked(s)` (slub.c:4079-4104): the online-CPU
/// drain driver. The first loop applies `has_pcs_used`, sets
/// `sfw->skip`, initializes and queues each selected work item; it
/// does not execute the handler. The second loop calls `flush_work`
/// for every non-skipped online CPU, so all selected sheaves are
/// drained before this function returns. `flush_lock` is held across
/// both loops by `FlushBatch`; the `&mut SlubState` borrow supplies
/// the model's hotplug exclusion. DEAD cpus are absent from both
/// loops and remain owned by `slub_cpu_dead`. On a model failure the
/// batch cleans up outstanding work and restores the caller CPU.
pub fn flush_all_cpus_locked(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
) -> Result<(), SlabError> {
    // SAFETY: the batch is private to this call and is consumed by
    // `flush` before any borrowed object can be released. Its Drop
    // path cleans up queued work on an error return.
    let batch = unsafe {
        FlushBatch::queue(
            state,
            Some(model),
            Some(zonelist),
            cache_id,
            FlushHandler::Sheaves,
        )
    }?;
    batch.flush()
}

/// `flush_all(s)` (slub.c:4107-4111): `cpus_read_lock` +
/// [`flush_all_cpus_locked`] — the hotplug-read exclusion is the
/// `&mut SlubState` discipline.
pub fn flush_all(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
) -> Result<(), SlabError> {
    flush_all_cpus_locked(state, model, zonelist, cache_id)
}

/// `flush_rcu_sheaf(w)` (slub.c:4130-4151): the per-CPU work
/// handler — detach `pcs->rcu_free` under the sheaf lock and hand
/// it to `call_rcu(rcu_free_sheaf_nobarn)` beyond the lock, on the
/// CURRENT cpu (the callback trampoline switches it as in
/// [`flush_cpu_sheaves`]). NO gate: the caller queues it
/// unconditionally; a rejected handoff returns the sheaf to its
/// slot (the retention rule, [`pcs_flush_all`]).
fn flush_rcu_sheaf(state: &mut SlubState, cache_id: u32) -> Result<(), SlabError> {
    state.sheaf_lock(cache_id)?;
    let rcu_free = {
        let pcs = &mut state.cache_sheaves[cache_id as usize].percpu[state.current_cpu];
        let r = pcs.rcu_free;
        pcs.rcu_free = SHEAF_NONE;
        r
    };
    state.sheaf_unlock(cache_id)?;
    if rcu_free != SHEAF_NONE {
        if let Err(e) = state.rcu.call_rcu(RcuKind::SheafNoBarn(rcu_free, cache_id)) {
            state.cache_sheaves[cache_id as usize].percpu[state.current_cpu].rcu_free = rcu_free;
            return Err(e);
        }
    }
    Ok(())
}

/// Recover the embedded slot and run one handler in its target CPU
/// context. The slot borrow ends before the state/model mutable
/// reborrows are created; the callback error cell is outside `SlubState`,
/// so recording an error does not alias the slot being flushed.
unsafe fn run_flush_callback(w: *mut Work, handler: FlushHandler) {
    let (context, cache_id) = unsafe {
        let slot = &*(w as *const SlubFlushWorkSlot);
        (slot.context, slot.slot.s)
    };
    assert!(context.state != 0, "flush callback without state");
    if handler == FlushHandler::Sheaves {
        assert!(context.model != 0, "sheaf callback without model");
    }
    assert!(context.error != 0, "flush callback without error cell");
    let state_ptr = core::ptr::with_exposed_provenance_mut::<SlubState>(context.state);
    let model_ptr = core::ptr::with_exposed_provenance_mut::<c_void>(context.model);
    let zonelist_ptr = core::ptr::with_exposed_provenance::<usize>(context.zonelist);
    let error_ptr =
        core::ptr::with_exposed_provenance_mut::<Cell<Option<SlabError>>>(context.error);
    let expected =
        unsafe { core::ptr::addr_of_mut!((*state_ptr).slub_flush[context.cpu].slot.work) };
    assert!(expected == w, "flush callback received a foreign work item");

    let result = unsafe {
        let state = &mut *state_ptr;
        let previous_cpu = state.current_cpu;
        state.current_cpu = context.cpu;
        let result = match handler {
            FlushHandler::Sheaves => {
                let model = &mut *model_ptr.cast::<BuddyObjModel<'_>>();
                let zonelist = if context.zonelist_len == 0 {
                    &[]
                } else {
                    core::slice::from_raw_parts(zonelist_ptr, context.zonelist_len)
                };
                flush_cpu_sheaves(state, model, zonelist, cache_id)
            }
            FlushHandler::RcuSheaves => flush_rcu_sheaf(state, cache_id),
        };
        state.current_cpu = previous_cpu;
        result
    };
    if let Err(error) = result {
        unsafe {
            if (*error_ptr).get().is_none() {
                (*error_ptr).set(Some(error));
            }
        }
    }
}

/// `INIT_WORK(&sfw->work, flush_cpu_sheaves)` dispatch trampoline.
unsafe extern "C" fn flush_cpu_sheaves_work(w: *mut Work) {
    unsafe { run_flush_callback(w, FlushHandler::Sheaves) }
}

/// `INIT_WORK(&sfw->work, flush_rcu_sheaf)` dispatch trampoline.
unsafe extern "C" fn flush_rcu_sheaf_work(w: *mut Work) {
    unsafe { run_flush_callback(w, FlushHandler::RcuSheaves) }
}

/// `flush_rcu_sheaves_on_cache(s)` (slub.c:4154-4182): queue
/// [`flush_rcu_sheaf`] on EVERY online cpu UNCONDITIONALLY —
/// "we don't check if rcu_free sheaf exists - racing
/// __kfree_rcu_sheaf() might have just removed it - by executing
/// flush_rcu_sheaf() on the cpu we make sure the
/// __kfree_rcu_sheaf() finished its call_rcu()" (slub.c:4163-4167).
/// `sfw->skip` stays untouched (the pin's `INIT_WORK` writes only
/// the work and `sfw->s`). The second loop flushes each work in
/// ascending cpu order after the complete queue loop.
pub fn flush_rcu_sheaves_on_cache(state: &mut SlubState, cache_id: u32) -> Result<(), SlabError> {
    // SAFETY: the private batch is consumed before the state borrow
    // ends. RCU's handler needs no model or zonelist context.
    let batch =
        unsafe { FlushBatch::queue(state, None, None, cache_id, FlushHandler::RcuSheaves) }?;
    batch.flush()
}

/// `deferred_work_barrier()` (slub.c:6581-6588): `for_each_possible_cpu
/// irq_work_sync(&per_cpu_ptr(&deferred_percpu_work, cpu)->work)` —
/// POSSIBLE cpus, not online (a dead cpu's queued work is also
/// waited for). Single-threaded flatten: each cpu's SYNC performs
/// that cpu's gated delivery — [`crate::defer::run_deferred_work`]
/// takes the pending flag before its body (the same clear-before-run
/// the scripted M delivery uses), so an idle cpu is a no-op.
pub fn deferred_work_barrier(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
) -> Result<(), SlabError> {
    let prev_cpu = state.current_cpu;
    for cpu in 0..NR_POSSIBLE_CPUS {
        state.current_cpu = cpu;
        let result = crate::defer::run_deferred_work(state, model, zonelist);
        state.current_cpu = prev_cpu;
        result?;
    }
    Ok(())
}

/// `flush_all_rcu_sheaves()` (slub.c:4185-4202, the
/// kvfree_rcu barrier driver): the [`deferred_work_barrier`] FIRST
/// ("Must be called before flush_rcu_sheaves_on_cache()" —
/// slub.c:6580: a sheaf `__kfree_rcu_sheaf` just detached from a
/// cpu must reach `call_rcu` BEFORE the per-cpu `rcu_free` drain,
/// else it is missed), then the unconditional per-cpu drain for
/// every sheaves cache (registry walk newest-first, the
/// [`slub_cpu_dead`] order), then [`crate::rcu::rcu_barrier`] to
/// wait for preceding handoffs only. `slab_mutex`/
/// `cpus_read_lock` are the `&mut SlubState` discipline.
pub fn flush_all_rcu_sheaves(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
) -> Result<(), SlabError> {
    deferred_work_barrier(state, model, zonelist)?;
    for id in (0..state.registry.len()).rev() {
        let s = cache_snapshot(state, id as u32)?;
        if s.sheaf_capacity == 0 {
            continue;
        }
        flush_rcu_sheaves_on_cache(state, id as u32)?;
    }
    crate::rcu::rcu_barrier(state, model, zonelist)
}

/// `slab_mem_going_offline_callback()` (slub.c:8535-8547): the
/// memory-offline sweep — EVERY registry cache gets the online drain
/// plus the node shrink (NO `cache_has_sheaves` gate on the calls:
/// a sheaves-less cache drains zero cpus through `has_pcs_used` and
/// shrinks its node lists normally). The pin ignores the per-cache
/// `__kmem_cache_do_shrink` returns and always returns 0; the model
/// propagates a bounded-model failure instead (the `slub_cpu_dead`
/// abort-walk precedent).
pub fn slab_mem_going_offline_callback(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
) -> Result<i32, SlabError> {
    for id in (0..state.registry.len()).rev() {
        flush_all_cpus_locked(state, model, zonelist, id as u32)?;
        crate::shrink::__kmem_cache_do_shrink(state, model, zonelist, id as u32)?;
    }
    Ok(0)
}

/// `slub_cpu_setup(cpu)` (slub.c:4206-4253): the `CPUHP_SLUB_DEAD`
/// STARTING callback — it installs a node barn into every sheaf
/// cache for a booting CPU's node when that node has none yet.
/// `cpu_to_node(cpu)` is node 0 for every CPU (the single-node
/// convention) and the `slab_barn_nodes` mask is `{0}` (the
/// `for_each_node_state(node, N_MEMORY)` init, slub.c:8757-8761 —
/// the init_chain step-4 recorded mask), so upstream's
/// `if (node_isset(nid, slab_barn_nodes)) return 0;` (:4216-4218)
/// is the ENTIRE function in this configuration: no state, no
/// failure. The barn-install loop behind that early return is the
/// multi-node path (recorded out of slice with the NUMA wiring).
pub fn slub_cpu_setup(_cpu: usize) -> Result<(), SlabError> {
    Ok(())
}

/// `slub_cpu_dead(cpu)` (slub.c:4255-4266): the `CPUHP_SLUB_DEAD`
/// teardown callback — drain the dead CPU's sheaves from EVERY
/// cache. Upstream takes `slab_mutex` and
/// `list_for_each_entry(s, &slab_caches, list)`; `list_add`
/// head-inserts (slab_common.c:257), so the walk visits the
/// NEWEST cache first — the registry's ids follow creation order,
/// so the model walks them descending. The `cache_has_sheaves(s)`
/// gate is applied at the [`__pcs_flush_all_cpu`] entry (the same
/// gate, as the module header records). `slab_mutex` exclusion is
/// the `&mut SlubState` discipline (every registry mutator holds
/// it — the lock-order audit, docs/inventory/slub-locking-audit.md);
/// the CPU is not executing, so no sheaf lock is taken (the
/// upstream :3081 comment).
///
/// This raw callback deliberately does NOT change `cpu_online` or check
/// registration. Those are CPUHP-core concerns: the pinned callback has
/// neither operation, and x86 has already cleared the online bit before
/// this control-CPU callback runs. Use [`cpuhp_offline`] for the serialized
/// lifecycle transition.
///
/// Upstream cannot fail (every callee is void); the model `Err`
/// paths are the bounded queues (`RcuQueueOverflow`, the flush
/// charging) and the out-of-range CPU (checked before any
/// mutation at the [`__pcs_flush_all_cpu`] entry). A model
/// failure aborts the walk: newer caches are already drained, the
/// failing cache keeps every slot it owns (`__pcs_flush_all_cpu`
/// clears a slot only after its handoff succeeded), and older
/// caches are untouched — a state upstream cannot reach, recorded
/// rather than hidden.
pub fn slub_cpu_dead(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    for id in (0..state.registry.len()).rev() {
        __pcs_flush_all_cpu(state, model, zonelist, id as u32, cpu)?;
    }
    Ok(())
}

fn slub_cpu_setup_callback(
    _state: &mut SlubState,
    _model: &mut BuddyObjModel<'_>,
    _zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    slub_cpu_setup(cpu)
}

fn slub_cpu_dead_callback(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    slub_cpu_dead(state, model, zonelist, cpu)
}

/// `cpuhp_setup_state_nocalls(CPUHP_SLUB_DEAD, "slub:dead",
/// slub_cpu_setup, slub_cpu_dead)` (slub.c:8796-8797), with the real
/// callback adapters installed in the fixed CPUHP registry.
pub fn register_slub_cpuhp(state: &mut SlubState) -> Result<(), SlabError> {
    state.cpuhp.setup_state_nocalls(
        crate::cpuhp::CPUHP_SLUB_DEAD,
        Some("slub:dead"),
        Some(slub_cpu_setup_callback),
        Some(slub_cpu_dead_callback),
    )
}
