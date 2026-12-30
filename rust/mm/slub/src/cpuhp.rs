// SPDX-License-Identifier: GPL-2.0-only
//! The fixed-state CPUHP callback registry and the serialized x86
//! `CPUHP_SLUB_DEAD` down path (kernel/cpu.c and include/linux/cpuhotplug.h,
//! pinned v7.3.9).
//!
//! This is deliberately a SLUB-context registry, not a claim that the whole
//! CPU hotplug implementation is complete.  The callback type carries the
//! live SLUB objects explicitly, so registration stores real Rust function
//! pointers and dispatch needs no type-erased pointer or hidden global.
//! Fixed states use the pin's numeric table; dynamic states fail loudly
//! instead of being silently assigned a fixed slot. A serialized-transition
//! guard rejects nested transitions and registration from callbacks.
//!
//! `cpuhp_offline` models the serialized x86 transition in which
//! `native_cpu_disable` clears `cpu_online` before the control-CPU prepare
//! callbacks run.  The raw `slub_cpu_dead` callback does not own that bit.
//! A failed teardown rolls back the hotplug *state* using the registered
//! startup callbacks, but does not restore the online mask here: the optional
//! architecture mask is cleared at entry and is not restored on failure.  The
//! complete IRQ/full-online handoff remains an open integration gate.  Partial
//! callback effects are retained, just as they are by the
//! pinned callback; model-only failures are returned to the caller.

use buddy::BuddyObjModel;
use core::sync::atomic::{AtomicU64, Ordering};

use crate::sheaf::{SlubState, NR_POSSIBLE_CPUS};
use crate::slab::SlabError;

/// `CPUHP_OFFLINE` (include/linux/cpuhotplug.h:61).
pub const CPUHP_OFFLINE: i32 = 0;
/// `CPUHP_SLUB_DEAD` (include/linux/cpuhotplug.h:71).
pub const CPUHP_SLUB_DEAD: i32 = 10;
/// `CPUHP_RCUTREE_PREP` (include/linux/cpuhotplug.h:104).
pub const CPUHP_RCUTREE_PREP: i32 = 43;
/// `CPUHP_AP_IDLE_DEAD` (include/linux/cpuhotplug.h:131).
pub const CPUHP_AP_IDLE_DEAD: i32 = 84;
/// `CPUHP_AP_OFFLINE` (include/linux/cpuhotplug.h:132).
pub const CPUHP_AP_OFFLINE: i32 = 85;
/// `CPUHP_BRINGUP_CPU` (include/linux/cpuhotplug.h:125), the last
/// control-CPU/BP state before the AP STARTING section.
pub const CPUHP_BRINGUP_CPU: i32 = 83;
/// `CPUHP_AP_ONLINE` (include/linux/cpuhotplug.h:189).
pub const CPUHP_AP_ONLINE: i32 = 141;
/// `CPUHP_TEARDOWN_CPU` (include/linux/cpuhotplug.h:190).
pub const CPUHP_TEARDOWN_CPU: i32 = 142;
/// `CPUHP_AP_ONLINE_IDLE` (include/linux/cpuhotplug.h:193).
pub const CPUHP_AP_ONLINE_IDLE: i32 = 143;
/// `CPUHP_ONLINE` (include/linux/cpuhotplug.h:246).  The values were
/// checked by compiling the unmodified enum at this pin.
pub const CPUHP_ONLINE: i32 = 235;
/// The table includes `CPUHP_ONLINE` itself; registration rejects it just
/// as `cpuhp_cb_check` does, while rollback can observe that terminal step.
pub const CPUHP_STATE_TABLE_LEN: usize = (CPUHP_ONLINE + 1) as usize;

/// Dynamic BP prepare range (include/linux/cpuhotplug.h:122-123).
pub const CPUHP_BP_PREPARE_DYN: i32 = 61;
pub const CPUHP_BP_PREPARE_DYN_END: i32 = 81;
/// Dynamic AP online range (include/linux/cpuhotplug.h:241-242).
pub const CPUHP_AP_ONLINE_DYN: i32 = 191;
pub const CPUHP_AP_ONLINE_DYN_END: i32 = 231;

/// A single-instance callback with the live SLUB context explicit.
///
/// The higher-ranked model and slice lifetimes are intentional: a registered
/// callback cannot retain a borrow of the caller's model or zonelist.
pub type CpuhpCallback =
    fn(&mut SlubState, &mut BuddyObjModel<'_>, &[usize], usize) -> Result<(), SlabError>;

/// `struct cpuhp_step`'s single-instance callback subset.
#[derive(Clone, Copy, Debug)]
pub struct CpuhpStep {
    pub name: &'static str,
    pub startup: Option<CpuhpCallback>,
    pub teardown: Option<CpuhpCallback>,
}

/// The fixed CPUHP step table and per-CPU transition state.
///
/// The table size is the pin's fixed enum table, not a synthetic registry
/// capacity.  Dynamic states are not allocated here; they return an error
/// until their allocator is implemented.
#[derive(Debug)]
pub struct CpuhpRegistry {
    steps: [Option<CpuhpStep>; CPUHP_STATE_TABLE_LEN],
    /// The latest registration result.  `kmem_cache_init` ignores the
    /// pinned return value, so the init chain records it here instead of
    /// turning an ignored C error into a new boot failure.
    pub registration_error: Option<SlabError>,
    /// CPU hotplug is serialized.  This guard rejects nested transitions and
    /// registration from a callback instead of allowing safe Rust reentry to
    /// corrupt the state machine.
    transition_active: bool,
    /// `struct cpuhp_cpu_state.state`, indexed by possible CPU.  The SLUB
    /// model's existing boot snapshot has every possible CPU online.
    pub cpu_state: [i32; NR_POSSIBLE_CPUS],
    /// `struct cpuhp_cpu_state.target`.
    pub target: [i32; NR_POSSIBLE_CPUS],
    /// `struct cpuhp_cpu_state.bringup`.
    pub bringup: [bool; NR_POSSIBLE_CPUS],
    /// `struct cpuhp_cpu_state.rollback`.
    pub rollback: [bool; NR_POSSIBLE_CPUS],
    /// The original teardown error, retained even if rollback also fails.
    pub last_error: [Option<SlabError>; NR_POSSIBLE_CPUS],
    /// The first startup/rollback error, if any. The pin warns and stops
    /// rollback; this model retains the error here. Console warning emission
    /// remains a separate layer and is not claimed by this return-value fix.
    pub rollback_error: [Option<SlabError>; NR_POSSIBLE_CPUS],
}

impl CpuhpRegistry {
    /// Fresh fixed table and the model's all-online boot snapshot.
    pub const fn new() -> Self {
        Self {
            steps: [None; CPUHP_STATE_TABLE_LEN],
            registration_error: None,
            transition_active: false,
            cpu_state: [CPUHP_ONLINE; NR_POSSIBLE_CPUS],
            target: [CPUHP_ONLINE; NR_POSSIBLE_CPUS],
            bringup: [true; NR_POSSIBLE_CPUS],
            rollback: [false; NR_POSSIBLE_CPUS],
            last_error: [None; NR_POSSIBLE_CPUS],
            rollback_error: [None; NR_POSSIBLE_CPUS],
        }
    }

    fn valid_state(state: i32) -> bool {
        state > CPUHP_OFFLINE && state < CPUHP_ONLINE
    }

    fn dynamic_state(state: i32) -> bool {
        (CPUHP_BP_PREPARE_DYN..=CPUHP_BP_PREPARE_DYN_END).contains(&state)
            || (CPUHP_AP_ONLINE_DYN..=CPUHP_AP_ONLINE_DYN_END).contains(&state)
    }

    /// `cpuhp_setup_state_nocalls` for a fixed, single-instance state.
    ///
    /// `invoke=false` means no startup callback is run for already-online
    /// CPUs.  A null name, an invalid state, a duplicate fixed state, and a
    /// dynamic state are distinct model errors; the first two correspond to
    /// the pin's `-EINVAL`, and the duplicate to `-EBUSY`.
    pub fn setup_state_nocalls(
        &mut self,
        state: i32,
        name: Option<&'static str>,
        startup: Option<CpuhpCallback>,
        teardown: Option<CpuhpCallback>,
    ) -> Result<(), SlabError> {
        if self.transition_active {
            return Err(SlabError::CpuhpRegistrationDuringTransition);
        }
        if !Self::valid_state(state) {
            return Err(SlabError::CpuhpInvalidState(state));
        }
        let Some(name) = name else {
            return Err(SlabError::CpuhpInvalidName);
        };
        if Self::dynamic_state(state) {
            return Err(SlabError::CpuhpDynamicStateUnsupported(state));
        }
        let slot = &mut self.steps[state as usize];
        if slot.is_some() {
            return Err(SlabError::CpuhpBusy(state));
        }
        *slot = Some(CpuhpStep {
            name,
            startup,
            teardown,
        });
        Ok(())
    }

    /// Whether a serialized transition currently owns the registry.
    pub fn transition_active(&self) -> bool {
        self.transition_active
    }

    /// Whether a fixed state has a registered name.
    pub fn is_registered(&self, state: i32) -> bool {
        usize::try_from(state)
            .ok()
            .and_then(|idx| self.steps.get(idx))
            .is_some_and(Option::is_some)
    }

    /// Fetch a callback without retaining a borrow across invocation.
    fn callback(&self, state: i32, bringup: bool) -> Option<CpuhpCallback> {
        let step = usize::try_from(state)
            .ok()
            .and_then(|idx| self.steps.get(idx))?
            .as_ref()?;
        if bringup {
            step.startup
        } else {
            step.teardown
        }
    }
}

impl Default for CpuhpRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Hold the serialized CPUHP transition for the duration of a callback walk.
/// The guard is released on ordinary errors and during unwinding alike; the
/// partial callback state is deliberately left for the caller to recover.
struct CpuhpTransitionGuard<'a> {
    state: &'a mut SlubState,
}

impl<'a> CpuhpTransitionGuard<'a> {
    fn new(state: &'a mut SlubState) -> Self {
        state.cpuhp.transition_active = true;
        Self { state }
    }
}

impl Drop for CpuhpTransitionGuard<'_> {
    fn drop(&mut self) {
        self.state.cpuhp.transition_active = false;
    }
}

/// RCU operations owned by one serialized offline transition.
///
/// The owner is called at the pinned points: the outgoing CPU's QS report,
/// the `CPUHP_RCUTREE_PREP` count update, and callback migration on the
/// control CPU before the lower control-CPU down walk. Validation happens
/// before any state mutation.
pub trait CpuhpRcuOwner {
    fn validate(&self, _outgoing: usize, _destination: usize) -> Result<(), SlabError> {
        Ok(())
    }

    /// Validate with the CPUHP state at entry. Owners with completed
    /// transition steps can reject an inconsistent partial state before the
    /// walk skips one of those steps. The default preserves the basic check
    /// for owners that do not track transition phase.
    fn validate_at(
        &self,
        outgoing: usize,
        destination: usize,
        _previous: i32,
    ) -> Result<(), SlabError> {
        self.validate(outgoing, destination)
    }

    /// Whether callback migration has completed for an owner with phase
    /// tracking. Owners without phase tracking retain the historical behavior
    /// and default to `true`.
    fn callbacks_migrated(&self) -> bool {
        true
    }

    /// Whether the online-count update has completed for an owner with phase
    /// tracking. Owners without phase tracking default to `true`.
    fn dead_count_updated(&self) -> bool {
        true
    }

    fn report_dead(&mut self, cpu: usize);
    fn dead_cpu(&mut self, cpu: usize);
    fn migrate_callbacks(&mut self, outgoing: usize, destination: usize);
    /// Migrate the SLUB deferred-reclamation queues as well as the GP
    /// machine's callback lists.  The owner commits `callbacks_migrated` only
    /// after this second leg succeeds, so a retry cannot skip queued slabs or
    /// sheaves.  The live owner allocates a fresh barrier token for this leg.
    fn migrate_slub_callbacks(
        &mut self,
        outgoing: usize,
        destination: usize,
        state: &mut SlubState,
        model: &mut BuddyObjModel<'_>,
    ) -> Result<(), SlabError>;
}

struct OfflineRcuContext<'a> {
    owner: &'a mut dyn CpuhpRcuOwner,
    destination: usize,
}

/// Restore the destination CPU's IRQ word after callback migration, including
/// unwinding. The outgoing CPU remains interrupt-disabled after its death.
struct CpuIrqGuard {
    // The cell is inside the caller's pinned SlubState allocation.  The
    // offline walk never moves that allocation or its CpuState array.  The
    // guard is dropped before any later access to state.cpus; the SLUB queue
    // migration below touches only the disjoint RCU fields.
    cpu: *const crate::lock::CpuState,
    saved: bool,
}

impl CpuIrqGuard {
    fn new(cpu: &crate::lock::CpuState) -> Self {
        let saved = cpu.interrupts_enabled();
        cpu.replace_interrupts_enabled(false);
        Self {
            cpu: core::ptr::from_ref(cpu),
            saved,
        }
    }
}

#[allow(unsafe_code)]
impl Drop for CpuIrqGuard {
    fn drop(&mut self) {
        // SAFETY: the offline walk holds the SlubState borrow for this
        // guard's entire lifetime, so the cell cannot be moved or freed.
        // No mutable access to this CpuState occurs until after Drop.
        unsafe { (*self.cpu).restore_interrupts_enabled(self.saved) };
    }
}

/// Completed RCU steps for one serialized offline transition.  This is
/// progress metadata only; it does not retain the GP or per-CPU guards between
/// calls.  A wrapper can resume an interrupted walk without duplicating a step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RcuOfflineProgress {
    reported_dead: bool,
    callbacks_migrated: bool,
    dead_count_updated: bool,
}

/// A production RCU owner backed by the real GP machine, per-CPU bank, and
/// outgoing task. The guards are acquired in the established GP-then-bank
/// order and held for the complete offline operation.
pub struct RcuOfflineOwner {
    gp: rcu::slot::Guard<rcu::gp::Machine>,
    cpus: rcu::slot::SharedGuard<[rcu::RcuDataCell; rcu::gp::RCU_MODEL_CPUS]>,
    task_id: usize,
    /// Completed steps are idempotent so a caller can retry this same
    /// transition owner after a later callback fails. A new offline/online
    /// cycle requires a fresh owner.
    reported_dead: bool,
    callbacks_migrated: bool,
    dead_count_updated: bool,
}

impl RcuOfflineOwner {
    pub fn new(task_id: usize) -> Result<Self, SlabError> {
        Self::resume(task_id, RcuOfflineProgress::default())
    }

    /// Reacquire the guards for a retry and restore only the completed-step
    /// metadata.  The owner still validates the live outgoing/destination
    /// state before the callback walk can mutate it.
    pub fn resume(task_id: usize, progress: RcuOfflineProgress) -> Result<Self, SlabError> {
        if task_id >= task::nr_tasks() {
            return Err(SlabError::RcuCpuUnavailable(task_id));
        }
        let (gp, cpus) = loop {
            if let Some(state) = rcu::gp::try_poll_state() {
                break state;
            }
            core::hint::spin_loop();
        };
        if gp.state.ncpus == 0 {
            return Err(SlabError::RcuCpuUnavailable(task_id));
        }
        Ok(Self {
            gp,
            cpus,
            task_id,
            reported_dead: progress.reported_dead,
            callbacks_migrated: progress.callbacks_migrated,
            dead_count_updated: progress.dead_count_updated,
        })
    }

    pub fn progress(&self) -> RcuOfflineProgress {
        RcuOfflineProgress {
            reported_dead: self.reported_dead,
            callbacks_migrated: self.callbacks_migrated,
            dead_count_updated: self.dead_count_updated,
        }
    }
}

#[allow(unsafe_code)]
impl CpuhpRcuOwner for RcuOfflineOwner {
    fn validate(&self, outgoing: usize, destination: usize) -> Result<(), SlabError> {
        if outgoing >= self.cpus.len() {
            return Err(SlabError::CpuOutOfRange(outgoing));
        }
        if destination >= self.cpus.len() {
            return Err(SlabError::CpuOutOfRange(destination));
        }
        if task::task_cpu(self.task_id) != outgoing {
            return Err(SlabError::CpuMigrationBlocked(outgoing));
        }
        if !self.reported_dead && !self.cpus[outgoing].cpu_started {
            return Err(SlabError::RcuCpuUnavailable(outgoing));
        }
        if !self.cpus[destination].cpu_started {
            return Err(SlabError::RcuCpuUnavailable(destination));
        }
        Ok(())
    }

    fn validate_at(
        &self,
        outgoing: usize,
        destination: usize,
        previous: i32,
    ) -> Result<(), SlabError> {
        self.validate(outgoing, destination)?;
        if self.reported_dead && self.cpus[outgoing].cpu_started {
            return Err(SlabError::CpuhpInvalidState(previous));
        }
        if self.callbacks_migrated && !self.reported_dead
            || self.dead_count_updated && !self.callbacks_migrated
        {
            return Err(SlabError::CpuhpInvalidState(previous));
        }
        // The idle report and callback migration precede every control-CPU
        // state below CPUHP_AP_IDLE_DEAD. The online-count update precedes
        // every state below CPUHP_RCUTREE_PREP - 1. The exact boundary states
        // are recoverable: state 84 may resume migration and state 42 may
        // resume the count update. Lower states cannot skip those operations.
        if previous <= CPUHP_AP_IDLE_DEAD && !self.reported_dead {
            return Err(SlabError::CpuhpInvalidState(previous));
        }
        if previous < CPUHP_AP_IDLE_DEAD && self.reported_dead && !self.callbacks_migrated {
            return Err(SlabError::CpuhpInvalidState(previous));
        }
        if previous < CPUHP_RCUTREE_PREP - 1 && !self.dead_count_updated {
            return Err(SlabError::CpuhpInvalidState(previous));
        }
        Ok(())
    }

    fn callbacks_migrated(&self) -> bool {
        self.callbacks_migrated
    }

    fn dead_count_updated(&self) -> bool {
        self.dead_count_updated
    }

    fn report_dead(&mut self, cpu: usize) {
        if self.reported_dead {
            return;
        }
        assert!(
            self.cpus[cpu].cpu_started,
            "outgoing RCU CPU is not started"
        );
        assert_eq!(
            task::task_cpu(self.task_id),
            cpu,
            "outgoing task CPU mismatch"
        );
        let mut current = task::task_mut(self.task_id);
        // SAFETY: the owner holds the GP and per-CPU bank guards for the whole
        // transition, and the task guard keeps the reader alive for the report.
        unsafe {
            self.gp
                .rcutree_report_cpu_dead(&self.cpus[..], cpu, &mut *current)
        };
        self.reported_dead = true;
    }

    fn dead_cpu(&mut self, _cpu: usize) {
        if self.dead_count_updated {
            return;
        }
        assert!(
            self.gp.state.n_online_cpus > 0,
            "RCU online count underflow"
        );
        self.gp.rcutree_dead_cpu();
        self.dead_count_updated = true;
    }

    fn migrate_callbacks(&mut self, outgoing: usize, destination: usize) {
        if self.callbacks_migrated {
            return;
        }
        assert!(
            !self.cpus[outgoing].cpu_started,
            "outgoing RCU CPU still started"
        );
        assert!(
            self.cpus[destination].cpu_started,
            "migration destination is not started"
        );
        // SAFETY: both cells and every callback head remain stable under the
        // owner's GP and per-CPU bank guards.
        unsafe {
            self.gp
                .rcutree_migrate_callbacks(&self.cpus[..], outgoing, destination)
        };
        // The SLUB queue leg below owns the completion flag.  The GP list is
        // idempotent on retry, but a failed SLUB preflight must leave the
        // transition retryable instead of marking both legs complete.
    }

    fn migrate_slub_callbacks(
        &mut self,
        outgoing: usize,
        destination: usize,
        state: &mut SlubState,
        model: &mut BuddyObjModel<'_>,
    ) -> Result<(), SlabError> {
        if state.rcu_for_cpu_ref(outgoing)?.pending_len() == 0 {
            self.callbacks_migrated = true;
            return Ok(());
        }
        let barrier_id = state
            .next_rcu_barrier_id
            .checked_add(1)
            .ok_or(SlabError::RcuQueueOverflow)?;
        crate::rcu::migrate_rcu_callbacks(state, model, outgoing, destination, barrier_id)?;
        state.next_rcu_barrier_id = barrier_id;
        self.callbacks_migrated = true;
        Ok(())
    }
}

/// Roll back the state after a failed down callback.
///
/// `cpuhp_next_state` decrements `st->state` before invoking the callback.
/// `cpuhp_reset_state` then increments it back to the failed state and the
/// startup range starts at the following state.  Thus the failed state's
/// own startup callback is not rerun. Rollback stops at the first startup
/// error, preserving that partial state. The rollback error remains in
/// `rollback_error`; the original down error remains the returned error, as
/// with the pin's `WARN_ON` rollback invocation.
fn rollback_after_failure(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    previous: i32,
    failed: i32,
) {
    state.cpuhp.cpu_state[cpu] = failed;
    state.cpuhp.target[cpu] = previous;
    state.cpuhp.bringup[cpu] = true;
    state.cpuhp.rollback[cpu] = true;

    // Reuse the pinned increasing-state startup walk used by
    // `cpuhp_up_callbacks`; stop at the first error and preserve the partial
    // state instead of continuing to the original state.
    let result = invoke_up_range(
        state,
        model,
        zonelist,
        cpu,
        failed,
        previous,
        UpRangeMode::Stop,
    );
    if let Err(error) = result {
        state.cpuhp.rollback_error[cpu] = Some(error);
        return;
    }
    state.cpuhp.cpu_state[cpu] = previous;
}

/// Serialize the x86 online-to-offline transition through registered
/// single-instance callbacks.
///
/// The caller must already have serialized hotplug and disabled the CPU's
/// execution/IRQ path.  This function performs the model's online-mask
/// transition and the control-CPU callback range; it does not claim to implement
/// `stop_machine`, AP idle death, or the architecture's rollback caller.
///
/// On a teardown error the original error is returned after state rollback,
/// with `last_error` retaining it. If rollback itself fails, the original
/// error is still returned and the rollback error remains in `rollback_error`,
/// matching the pin's `WARN_ON` rollback invocation. The online bit stays
/// cleared in either case; restoring it is a separate architecture operation
/// and is intentionally not fabricated here.
pub fn cpuhp_offline(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    if state.cpuhp.transition_active {
        return Err(SlabError::CpuhpTransitionActive);
    }
    let guard = CpuhpTransitionGuard::new(state);
    cpuhp_offline_inner(&mut *guard.state, model, zonelist, cpu, None, None)
}

/// Run the offline walk with an explicit RCU owner. The destination must be a
/// different online CPU; validation and the owner's task/CPU checks happen
/// before any mask or callback state changes.
pub fn cpuhp_offline_with_owner(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    destination: usize,
    owner: &mut dyn CpuhpRcuOwner,
) -> Result<(), SlabError> {
    cpuhp_offline_with_owner_impl(state, model, zonelist, cpu, destination, owner, None)
}

/// Owner-driven offline walk with the architecture online mask cleared at
/// the same `remove_cpu_from_maps` point as `state.cpu_online`.  The mask is
/// updated before RCU reporting and before the caller's device-core commit;
/// a later teardown error does not restore it.
pub fn cpuhp_offline_with_owner_and_mask(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    destination: usize,
    owner: &mut dyn CpuhpRcuOwner,
    online_mask: &AtomicU64,
) -> Result<(), SlabError> {
    cpuhp_offline_with_owner_impl(
        state,
        model,
        zonelist,
        cpu,
        destination,
        owner,
        Some(online_mask),
    )
}

fn cpuhp_offline_with_owner_impl(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    destination: usize,
    owner: &mut dyn CpuhpRcuOwner,
    online_mask: Option<&AtomicU64>,
) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    if state.cpuhp.transition_active {
        return Err(SlabError::CpuhpTransitionActive);
    }
    if state.cpuhp.cpu_state[cpu] == CPUHP_OFFLINE {
        let result = cpuhp_offline(state, model, zonelist, cpu);
        if result.is_ok() {
            if let Some(mask) = online_mask {
                clear_online_mask(mask, cpu);
            }
        }
        return result;
    }
    if state.cpuhp.callback(CPUHP_RCUTREE_PREP, true).is_some()
        || state.cpuhp.callback(CPUHP_RCUTREE_PREP, false).is_some()
    {
        return Err(SlabError::CpuhpBusy(CPUHP_RCUTREE_PREP));
    }
    if destination >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(destination));
    }
    if destination == cpu || !state.cpu_online[destination] {
        return Err(SlabError::RcuBarrierStall);
    }
    owner.validate_at(cpu, destination, state.cpuhp.cpu_state[cpu])?;
    let guard = CpuhpTransitionGuard::new(state);
    let mut context = OfflineRcuContext { owner, destination };
    cpuhp_offline_inner(
        &mut *guard.state,
        model,
        zonelist,
        cpu,
        Some(&mut context),
        online_mask,
    )
}

fn clear_online_mask(mask: &AtomicU64, cpu: usize) {
    mask.fetch_and(!(1u64 << cpu), Ordering::SeqCst);
}

fn cpuhp_offline_inner(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    mut rcu: Option<&mut OfflineRcuContext>,
    online_mask: Option<&AtomicU64>,
) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    let previous = state.cpuhp.cpu_state[cpu];
    if !(CPUHP_OFFLINE..=CPUHP_ONLINE).contains(&previous) {
        return Err(SlabError::CpuhpInvalidState(previous));
    }

    state.cpuhp.target[cpu] = CPUHP_OFFLINE;
    state.cpuhp.bringup[cpu] = false;
    state.cpuhp.rollback[cpu] = false;
    state.cpuhp.last_error[cpu] = None;
    state.cpuhp.rollback_error[cpu] = None;

    // x86 native_cpu_disable -> remove_cpu_from_maps runs before the
    // control-CPU CPUHP_SLUB_DEAD teardown (arch/x86/kernel/smpboot.c:1349-1372).
    state.cpu_online[cpu] = false;
    if let Some(mask) = online_mask {
        clear_online_mask(mask, cpu);
    }
    if previous == CPUHP_OFFLINE {
        return Ok(());
    }
    if rcu.is_some() {
        // The outgoing CPU must not introduce a new reader after this point.
        // The optional architecture mask was cleared above; the IRQ handoff
        // remains a separate integration boundary.  The RCU report itself is deferred to the
        // pinned idle-dead transition below.
        state.cpus[cpu].set_interrupts_enabled(false);
    }

    if let Some(context) = rcu.as_mut() {
        // A retry can enter exactly at the idle-dead state after the report
        // completed but before callback migration unwound. Resume only that
        // missing operation, with the destination IRQ restoration guard.
        if previous == CPUHP_AP_IDLE_DEAD && !context.owner.callbacks_migrated() {
            let _irq = CpuIrqGuard::new(&state.cpus[context.destination]);
            context.owner.migrate_callbacks(cpu, context.destination);
            if let Err(error) =
                context
                    .owner
                    .migrate_slub_callbacks(cpu, context.destination, state, model)
            {
                state.cpuhp.last_error[cpu] = Some(error);
                return Err(error);
            }
        }
        // Likewise, state 42 is the pre-count-update position left by
        // cpuhp_next_state. Complete only a missing count update on retry.
        if previous == CPUHP_RCUTREE_PREP - 1 && !context.owner.dead_count_updated() {
            context.owner.dead_cpu(cpu);
        }
    }

    let mut current = previous;
    while current > CPUHP_OFFLINE {
        if current == CPUHP_AP_OFFLINE {
            if let Some(context) = rcu.as_mut() {
                // `do_idle` reports the outgoing CPU at CPUHP_AP_OFFLINE and
                // changes its state to CPUHP_AP_IDLE_DEAD. `takedown_cpu` then
                // migrates callbacks on the control CPU before the lower
                // control callback range resumes. Keep the destination IRQ
                // restoration scoped to the migration, including unwinding.
                context.owner.report_dead(cpu);
                state.cpuhp.cpu_state[cpu] = CPUHP_AP_IDLE_DEAD;
                {
                    let _irq = CpuIrqGuard::new(&state.cpus[context.destination]);
                    context.owner.migrate_callbacks(cpu, context.destination);
                    if let Err(error) =
                        context
                            .owner
                            .migrate_slub_callbacks(cpu, context.destination, state, model)
                    {
                        state.cpuhp.last_error[cpu] = Some(error);
                        return Err(error);
                    }
                }
                current = CPUHP_AP_IDLE_DEAD;
                continue;
            }
        }
        // cpuhp_next_state returns the callback state in `current` but
        // leaves st->state at current - 1 while that callback runs.
        let step = current;
        current -= 1;
        state.cpuhp.cpu_state[cpu] = current;
        if step == CPUHP_RCUTREE_PREP {
            if let Some(context) = rcu.as_mut() {
                context.owner.dead_cpu(cpu);
            }
        }
        if let Some(callback) = state.cpuhp.callback(step, false) {
            if let Err(error) = callback(state, model, zonelist, cpu) {
                state.cpuhp.last_error[cpu] = Some(error);
                rollback_after_failure(state, model, zonelist, cpu, previous, step);
                return Err(error);
            }
        }
        // Unregistered/empty steps are skipped by cpuhp_next_state.  A
        // registered step with no callback has the pin's warn-and-continue
        // behavior; console warning emission remains the console layer's
        // recorded boundary, while control flow stays identical.
    }
    state.cpuhp.cpu_state[cpu] = CPUHP_OFFLINE;
    Ok(())
}

/// Serialize the control-CPU/BP portion of an up transition through
/// registered single-instance startup callbacks.
///
/// `target` is bounded by `CPUHP_BRINGUP_CPU`, the last state before the AP
/// STARTING section. This is the pinned `cpuhp_up_callbacks` operation, not a
/// complete x86 online transition: `notify_cpu_starting`, the later AP online
/// states, RCU publication, and the architecture's online-mask update remain
/// separate integration steps. In particular, this function never sets
/// `cpu_online` itself.
///
/// A startup failure first undoes the state increment, then runs teardown
/// callbacks back to the previous state. The failed state's own startup is
/// not rerun. Rollback stops at its first failing teardown, preserving the
/// partial state and both errors. The original startup error is returned;
/// it remains in `last_error`, and a rollback error remains in
/// `rollback_error`, matching the pin's `WARN_ON` rollback invocation.
pub fn cpuhp_up_callbacks(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    target: i32,
) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    if state.cpuhp.transition_active {
        return Err(SlabError::CpuhpTransitionActive);
    }
    let guard = CpuhpTransitionGuard::new(state);
    cpuhp_up_callbacks_inner(&mut *guard.state, model, zonelist, cpu, target, target)
}

/// Run the control-CPU/BP walk while preserving the final AP/online target.
/// This is the `_cpu_up` split: the BP range ends at `CPUHP_BRINGUP_CPU`, but
/// `st->target` continues to name the final requested state.
pub fn cpuhp_up_callbacks_with_target(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    target: i32,
) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    if !(CPUHP_BRINGUP_CPU..=CPUHP_ONLINE).contains(&target) {
        return Err(SlabError::CpuhpInvalidState(target));
    }
    if state.cpuhp.transition_active {
        return Err(SlabError::CpuhpTransitionActive);
    }
    let guard = CpuhpTransitionGuard::new(state);
    cpuhp_up_callbacks_inner(
        &mut *guard.state,
        model,
        zonelist,
        cpu,
        CPUHP_BRINGUP_CPU,
        target,
    )
}

fn cpuhp_up_callbacks_inner(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    bp_target: i32,
    final_target: i32,
) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    if !(CPUHP_OFFLINE..=CPUHP_BRINGUP_CPU).contains(&bp_target) {
        return Err(SlabError::CpuhpInvalidState(bp_target));
    }
    if final_target < bp_target || final_target > CPUHP_ONLINE {
        return Err(SlabError::CpuhpInvalidState(final_target));
    }
    let previous = state.cpuhp.cpu_state[cpu];
    // _cpu_up returns without changing state when the requested target has
    // already been reached, including a later AP state.
    if previous >= final_target {
        return Ok(());
    }
    if previous > bp_target {
        // The AP hotplug thread owns the later states.  Preserve the final
        // target without rerunning the BP range.
        state.cpuhp.target[cpu] = final_target;
        state.cpuhp.bringup[cpu] = true;
        state.cpuhp.rollback[cpu] = false;
        return Ok(());
    }
    if !(CPUHP_OFFLINE..=bp_target).contains(&previous) {
        return Err(SlabError::CpuhpInvalidState(previous));
    }

    state.cpuhp.target[cpu] = final_target;
    state.cpuhp.bringup[cpu] = true;
    state.cpuhp.rollback[cpu] = false;
    state.cpuhp.last_error[cpu] = None;
    state.cpuhp.rollback_error[cpu] = None;

    invoke_up_range(
        state,
        model,
        zonelist,
        cpu,
        previous,
        bp_target,
        UpRangeMode::Rollback,
    )?;

    state.cpuhp.cpu_state[cpu] = bp_target;
    state.cpuhp.target[cpu] = final_target;
    state.cpuhp.bringup[cpu] = true;
    state.cpuhp.rollback[cpu] = false;
    // The architecture owns cpu_online and the later AP/RCU publication.
    Ok(())
}

/// `notify_cpu_starting`: advance the AP STARTING range without failing the
/// transition.  The final online target is retained, but the online mask is
/// deliberately not published here.
pub fn notify_cpu_starting(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    target: i32,
) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    if !(CPUHP_OFFLINE..=CPUHP_ONLINE).contains(&target) {
        return Err(SlabError::CpuhpInvalidState(target));
    }
    if state.cpuhp.transition_active {
        return Err(SlabError::CpuhpTransitionActive);
    }
    let guard = CpuhpTransitionGuard::new(state);
    notify_cpu_starting_inner(&mut *guard.state, model, zonelist, cpu, target)
}

fn notify_cpu_starting_inner(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    target: i32,
) -> Result<(), SlabError> {
    let previous = state.cpuhp.cpu_state[cpu];
    let ap_target = target.min(CPUHP_AP_ONLINE);
    if previous >= ap_target {
        return Ok(());
    }
    if !(CPUHP_OFFLINE..=CPUHP_ONLINE).contains(&previous) {
        return Err(SlabError::CpuhpInvalidState(previous));
    }
    state.cpuhp.bringup[cpu] = true;
    state.cpuhp.rollback[cpu] = false;
    invoke_up_range_nofail(state, model, zonelist, cpu, previous, ap_target);
    state.cpuhp.cpu_state[cpu] = ap_target;
    Ok(())
}

/// Publish the architecture online bit after AP STARTING.  This is separate
/// from the callback walk and is idempotent, like `set_cpu_online`.
pub fn set_cpu_online(state: &mut SlubState, cpu: usize, online: bool) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    state.cpu_online[cpu] = online;
    Ok(())
}

/// Advance the AP hotplug-thread online range after mask publication.  Callback
/// failures use the existing rollback path and retain the original error.
pub fn cpuhp_ap_online(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    target: i32,
) -> Result<(), SlabError> {
    if cpu >= NR_POSSIBLE_CPUS {
        return Err(SlabError::CpuOutOfRange(cpu));
    }
    if !(CPUHP_AP_ONLINE..=CPUHP_ONLINE).contains(&target) {
        return Err(SlabError::CpuhpInvalidState(target));
    }
    if state.cpuhp.transition_active {
        return Err(SlabError::CpuhpTransitionActive);
    }
    let guard = CpuhpTransitionGuard::new(state);
    cpuhp_ap_online_inner(&mut *guard.state, model, zonelist, cpu, target)
}

fn cpuhp_ap_online_inner(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    target: i32,
) -> Result<(), SlabError> {
    let previous = state.cpuhp.cpu_state[cpu];
    if previous >= target {
        return Ok(());
    }
    if !(CPUHP_AP_ONLINE..=CPUHP_ONLINE).contains(&previous) {
        return Err(SlabError::CpuhpInvalidState(previous));
    }
    state.cpuhp.target[cpu] = target;
    state.cpuhp.bringup[cpu] = true;
    state.cpuhp.rollback[cpu] = false;
    invoke_up_range(
        state,
        model,
        zonelist,
        cpu,
        previous,
        target,
        UpRangeMode::Rollback,
    )?;
    state.cpuhp.cpu_state[cpu] = target;
    state.cpuhp.target[cpu] = target;
    state.cpuhp.bringup[cpu] = true;
    state.cpuhp.rollback[cpu] = false;
    Ok(())
}

/// Undo a failed control-CPU up walk. The failed startup has already run; start one
/// state below it and invoke teardown callbacks in decreasing state order.
/// A rollback error stops the walk at the state decremented before that
/// callback, just like cpuhp_invoke_callback_range's early return.
fn rollback_after_up_failure(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    previous: i32,
    failed: i32,
    original: SlabError,
) -> Result<(), SlabError> {
    state.cpuhp.target[cpu] = previous;
    state.cpuhp.bringup[cpu] = false;
    state.cpuhp.rollback[cpu] = true;

    let mut current = failed - 1;
    state.cpuhp.cpu_state[cpu] = current;
    let mut rollback_failed = false;
    while current > previous {
        let step = current;
        current -= 1;
        state.cpuhp.cpu_state[cpu] = current;
        if let Some(callback) = state.cpuhp.callback(step, false) {
            if let Err(error) = callback(state, model, zonelist, cpu) {
                state.cpuhp.rollback_error[cpu] = Some(error);
                rollback_failed = true;
                break;
            }
        }
    }

    if !rollback_failed {
        state.cpuhp.cpu_state[cpu] = previous;
    }
    Err(original)
}

#[derive(Clone, Copy)]
enum UpRangeMode {
    /// Stop at the first error and undo the up transition.
    Rollback,
    /// Stop at the first error without starting another rollback.
    Stop,
}

/// Invoke startup callbacks in increasing state order. The state is advanced
/// before each callback, matching `cpuhp_next_state`. Normal up transitions
/// stop and roll back on the first error; offline rollback stops at the first
/// error without starting another rollback.
fn invoke_up_range(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    start: i32,
    target: i32,
    mode: UpRangeMode,
) -> Result<(), SlabError> {
    let mut current = start;
    while current < target {
        current += 1;
        state.cpuhp.cpu_state[cpu] = current;
        if let Some(callback) = state.cpuhp.callback(current, true) {
            if let Err(error) = callback(state, model, zonelist, cpu) {
                match mode {
                    UpRangeMode::Rollback => {
                        state.cpuhp.last_error[cpu] = Some(error);
                        return rollback_after_up_failure(
                            state, model, zonelist, cpu, start, current, error,
                        );
                    }
                    UpRangeMode::Stop => return Err(error),
                }
            }
        }
    }
    Ok(())
}

/// Invoke startup callbacks through `target` without aborting on callback
/// errors.  The first error remains observable in `last_error`, while later
/// states still run, matching `cpuhp_invoke_callback_range_nofail`.
fn invoke_up_range_nofail(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    start: i32,
    target: i32,
) {
    let mut current = start;
    while current < target {
        current += 1;
        state.cpuhp.cpu_state[cpu] = current;
        if let Some(callback) = state.cpuhp.callback(current, true) {
            if let Err(error) = callback(state, model, zonelist, cpu) {
                if state.cpuhp.last_error[cpu].is_none() {
                    state.cpuhp.last_error[cpu] = Some(error);
                }
            }
        }
    }
}
