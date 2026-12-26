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
//! startup callbacks, but does not restore the online mask here: that is a
//! separate architecture/hotplug operation and remains an open integration
//! gate.  Partial callback effects are retained, just as they are by the
//! pinned callback; model-only failures are returned to the caller.

use buddy::BuddyObjModel;

use crate::sheaf::{SlubState, NR_POSSIBLE_CPUS};
use crate::slab::SlabError;

/// `CPUHP_OFFLINE` (include/linux/cpuhotplug.h:61).
pub const CPUHP_OFFLINE: i32 = 0;
/// `CPUHP_SLUB_DEAD` (include/linux/cpuhotplug.h:71).
pub const CPUHP_SLUB_DEAD: i32 = 10;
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
    /// The first startup/rollback error, if any (kernel/cpu.c warns and
    /// continues rollback; this model keeps that error observable).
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

/// Roll back the state after a failed down callback.
///
/// `cpuhp_next_state` decrements `st->state` before invoking the callback.
/// `cpuhp_reset_state` then increments it back to the failed state and the
/// startup range starts at the following state.  Thus the failed state's
/// own startup callback is not rerun.  Rollback callback errors are warned
/// about and do not stop the remaining rollback in the pin; this model keeps
/// the first error in `rollback_error` and reports it to the caller.
fn rollback_after_failure(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
    previous: i32,
    failed: i32,
) -> Result<(), SlabError> {
    state.cpuhp.cpu_state[cpu] = failed;
    state.cpuhp.target[cpu] = previous;
    state.cpuhp.bringup[cpu] = true;
    state.cpuhp.rollback[cpu] = true;

    let mut result = Ok(());
    let mut next = failed;
    while next < previous {
        next += 1;
        state.cpuhp.cpu_state[cpu] = next;
        if let Some(callback) = state.cpuhp.callback(next, true) {
            if let Err(error) = callback(state, model, zonelist, cpu) {
                if result.is_ok() {
                    state.cpuhp.rollback_error[cpu] = Some(error);
                    result = Err(error);
                }
            }
        }
    }
    state.cpuhp.cpu_state[cpu] = previous;
    result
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
/// with `last_error` retaining it.  If rollback itself fails,
/// `CpuhpRollbackFailed` is returned and both errors remain inspectable.
/// The online bit stays cleared in either case; restoring it is a separate
/// architecture operation and is intentionally not fabricated here.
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
    state.cpuhp.transition_active = true;
    let result = cpuhp_offline_inner(state, model, zonelist, cpu);
    state.cpuhp.transition_active = false;
    result
}

fn cpuhp_offline_inner(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cpu: usize,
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
    if previous == CPUHP_OFFLINE {
        return Ok(());
    }

    let mut current = previous;
    while current > CPUHP_OFFLINE {
        // cpuhp_next_state returns the callback state in `current` but
        // leaves st->state at current - 1 while that callback runs.
        let step = current;
        current -= 1;
        state.cpuhp.cpu_state[cpu] = current;
        if let Some(callback) = state.cpuhp.callback(step, false) {
            if let Err(error) = callback(state, model, zonelist, cpu) {
                state.cpuhp.last_error[cpu] = Some(error);
                return match rollback_after_failure(state, model, zonelist, cpu, previous, step) {
                    Ok(()) => Err(error),
                    Err(_) => Err(SlabError::CpuhpRollbackFailed),
                };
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
