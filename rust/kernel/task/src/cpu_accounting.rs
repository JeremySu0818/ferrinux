// SPDX-License-Identifier: GPL-2.0-only
//! Reentrant, lock-free CPU-time accounting state.
//!
//! Timer IRQ accounting can interrupt a syscall while its task guard is live.
//! These fields therefore live outside the task-slot borrow and use atomics.
//! Timestamp updates use CAS so an interrupted writer cannot be duplicated or
//! followed by a stale timestamp. Nanosleep generation, clock, active, and
//! fired state share one atomic word: a tick claims expiry with a CAS on that
//! word, so a rearm or disarm cannot leave a stale fired bit behind. Arm and
//! disarm are serialized process-context transitions (the payload disables
//! IRQs around them); the tick path never waits for either transition.

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuClockClass {
    Prof = 0,
    Virt = 1,
    Sched = 2,
}

const ON_CPU: u32 = 1 << 0;
const USER_MODE: u32 = 1 << 1;
const ACCOUNTING_ACTIVE: u32 = 1 << 2;

const NS_ACTIVE: u64 = 1 << 0;
const NS_FIRED: u64 = 1 << 1;
const NS_CLOCK_SHIFT: u32 = 2;
const NS_GEN_SHIFT: u32 = 4;
const NS_GEN_MASK: u64 = (1u64 << (64 - NS_GEN_SHIFT)) - 1;

fn ns_make(generation: u64, active: bool, fired: bool, clock: CpuClockClass) -> u64 {
    ((generation & NS_GEN_MASK) << NS_GEN_SHIFT)
        | ((clock as u64) << NS_CLOCK_SHIFT)
        | if active { NS_ACTIVE } else { 0 }
        | if fired { NS_FIRED } else { 0 }
}

fn ns_generation(state: u64) -> u64 {
    state >> NS_GEN_SHIFT
}

fn ns_next_generation(state: u64) -> u64 {
    ns_generation(state).wrapping_add(1) & NS_GEN_MASK
}

fn ns_clock(state: u64) -> CpuClockClass {
    match (state >> NS_CLOCK_SHIFT) & 3 {
        0 => CpuClockClass::Prof,
        1 => CpuClockClass::Virt,
        2 => CpuClockClass::Sched,
        _ => panic!("invalid CPU clock class"),
    }
}

pub(crate) struct CpuAccounting {
    utime: AtomicU64,
    stime: AtomicU64,
    sum_exec_runtime: AtomicU64,
    exec_start: AtomicU64,
    /// `exec_start - sum_exec_runtime` for the active on-CPU interval. It
    /// remains constant while the task stays on-CPU, so concurrent readers and
    /// IRQ ticks compute `sum_exec_runtime.max(now.saturating_sub(bias))`
    /// without double-counting, backwards jumps, or unsigned wraparound.
    runtime_bias: AtomicU64,
    flags: AtomicU32,
    nanosleep_deadline: AtomicU64,
    nanosleep_state: AtomicU64,
}

impl CpuAccounting {
    pub(crate) const fn new() -> Self {
        Self {
            utime: AtomicU64::new(0),
            stime: AtomicU64::new(0),
            sum_exec_runtime: AtomicU64::new(0),
            exec_start: AtomicU64::new(0),
            runtime_bias: AtomicU64::new(0),
            flags: AtomicU32::new(0),
            nanosleep_deadline: AtomicU64::new(0),
            nanosleep_state: AtomicU64::new(0),
        }
    }

    fn flag(&self, bit: u32) -> bool {
        self.flags.load(Ordering::Acquire) & bit != 0
    }

    fn set_flag(&self, bit: u32, value: bool) {
        if value {
            self.flags.fetch_or(bit, Ordering::AcqRel);
        } else {
            self.flags.fetch_and(!bit, Ordering::AcqRel);
        }
    }

    fn active(&self) -> bool {
        self.flag(ACCOUNTING_ACTIVE)
    }

    fn on_cpu(&self) -> bool {
        self.flag(ON_CPU)
    }

    fn cpu_times_unlocked(&self, now: u64) -> Option<(u64, u64, u64)> {
        if !self.active() {
            return None;
        }
        loop {
            let on_cpu = self.on_cpu();
            let bias = self.runtime_bias.load(Ordering::Acquire);
            let sum = self.sum_exec_runtime.load(Ordering::Acquire);
            let utime = self.utime.load(Ordering::Acquire);
            let stime = self.stime.load(Ordering::Acquire);
            let bias_after = self.runtime_bias.load(Ordering::Acquire);
            let on_cpu_after = self.on_cpu();
            if on_cpu == on_cpu_after && bias == bias_after {
                let total = if on_cpu {
                    sum.max(now.saturating_sub(bias))
                } else {
                    sum
                };
                return Some((utime, stime, total));
            }
        }
    }

    pub(crate) fn cpu_times(&self, now: u64) -> Option<(u64, u64, u64)> {
        self.cpu_times_unlocked(now)
    }

    pub(crate) fn reset(&self) {
        self.flags.store(0, Ordering::Release);
        self.utime.store(0, Ordering::Release);
        self.stime.store(0, Ordering::Release);
        self.sum_exec_runtime.store(0, Ordering::Release);
        self.exec_start.store(0, Ordering::Release);
        self.runtime_bias.store(0, Ordering::Release);
        self.nanosleep_deadline.store(0, Ordering::Release);
        self.nanosleep_state.store(0, Ordering::Release);
    }

    pub(crate) fn init(&self, now: u64) {
        self.flags.store(0, Ordering::Release);
        self.utime.store(0, Ordering::Release);
        self.stime.store(0, Ordering::Release);
        self.sum_exec_runtime.store(0, Ordering::Release);
        self.exec_start.store(now, Ordering::Release);
        self.runtime_bias.store(now, Ordering::Release);
        self.nanosleep_deadline.store(0, Ordering::Release);
        self.nanosleep_state.store(0, Ordering::Release);
        self.flags
            .store(ON_CPU | ACCOUNTING_ACTIVE, Ordering::Release);
    }

    fn account_delta(&self, now: u64) {
        if !self.active() || !self.on_cpu() {
            return;
        }
        let bias = self.runtime_bias.load(Ordering::Acquire);
        if !self.on_cpu() {
            return;
        }
        let target = now.saturating_sub(bias);
        self.sum_exec_runtime.fetch_max(target, Ordering::AcqRel);
        self.exec_start.fetch_max(now, Ordering::AcqRel);
    }

    pub(crate) fn set_user_mode(&self, now: u64, user_mode: bool) {
        self.account_delta(now);
        self.set_flag(USER_MODE, user_mode);
    }

    pub(crate) fn set_on_cpu(&self, now: u64, on_cpu: bool) {
        if !self.active() {
            return;
        }
        if !on_cpu {
            self.account_delta(now);
            self.set_flag(ON_CPU, false);
            return;
        }
        if self.on_cpu() {
            self.account_delta(now);
            return;
        }
        let resume = self.exec_start.fetch_max(now, Ordering::AcqRel).max(now);
        let sum = self.sum_exec_runtime.load(Ordering::Acquire);
        self.runtime_bias
            .store(resume.saturating_sub(sum), Ordering::Release);
        self.set_flag(ON_CPU, true);
    }

    pub(crate) fn user_mode(&self) -> bool {
        self.flag(USER_MODE)
    }

    pub(crate) fn arm(&self, deadline: u64, clock: CpuClockClass) {
        // The caller serializes process-context arm/disarm transitions. First
        // invalidate the old generation so an in-flight tick cannot claim the
        // old deadline; publish the new deadline only after that invalidation.
        let state = self.nanosleep_state.load(Ordering::Acquire);
        let invalidated = ns_make(ns_next_generation(state), false, false, ns_clock(state));
        self.nanosleep_state.store(invalidated, Ordering::Release);
        self.nanosleep_deadline.store(deadline, Ordering::Release);
        let active = ns_make(ns_generation(invalidated), true, false, clock);
        self.nanosleep_state.store(active, Ordering::Release);
    }

    pub(crate) fn disarm(&self) {
        let state = self.nanosleep_state.load(Ordering::Acquire);
        let invalidated = ns_make(ns_next_generation(state), false, false, CpuClockClass::Prof);
        self.nanosleep_state.store(invalidated, Ordering::Release);
        self.nanosleep_deadline.store(0, Ordering::Release);
    }

    pub(crate) fn account_process_tick(&self, now: u64, user_tick: bool, cputime: u64) -> bool {
        self.account_delta(now);
        if self.active() && self.on_cpu() {
            if user_tick {
                self.utime.fetch_add(cputime, Ordering::Release);
            } else {
                self.stime.fetch_add(cputime, Ordering::Release);
            }
        }
        self.check_cpu_nanosleep(now)
    }

    fn check_cpu_nanosleep(&self, now: u64) -> bool {
        let state = self.nanosleep_state.load(Ordering::Acquire);
        if state & NS_ACTIVE == 0 {
            return false;
        }
        if state & NS_FIRED != 0 {
            return true;
        }
        let clock = ns_clock(state);
        let Some((utime, stime, sum_exec_runtime)) = self.cpu_times_unlocked(now) else {
            return false;
        };
        let sample = match clock {
            CpuClockClass::Prof => utime.wrapping_add(stime),
            CpuClockClass::Virt => utime,
            CpuClockClass::Sched => sum_exec_runtime,
        };
        if sample < self.nanosleep_deadline.load(Ordering::Acquire) {
            return false;
        }
        self.claim_nanosleep(state, clock)
    }

    fn claim_nanosleep(&self, state: u64, clock: CpuClockClass) -> bool {
        // The expected word includes generation, clock, active, and fired.
        // Arm/disarm changes that word before publishing a new deadline, so a
        // stale tick cannot write a fired bit after those transitions.
        let claimed = ns_make(ns_generation(state), true, true, clock);
        match self.nanosleep_state.compare_exchange(
            state,
            claimed,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => true,
            Err(current) => current & NS_ACTIVE != 0 && current & NS_FIRED != 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_nanosleep_claim_cannot_fire_after_disarm() {
        let accounting = CpuAccounting::new();
        accounting.init(0);
        accounting.arm(0, CpuClockClass::Virt);
        let stale = accounting.nanosleep_state.load(Ordering::Acquire);

        accounting.disarm();

        assert!(!accounting.claim_nanosleep(stale, CpuClockClass::Virt));
        assert!(!accounting.check_cpu_nanosleep(0));
    }

    #[test]
    fn stale_nanosleep_claim_cannot_fire_after_rearm() {
        let accounting = CpuAccounting::new();
        accounting.init(0);
        accounting.arm(100, CpuClockClass::Virt);
        let stale = accounting.nanosleep_state.load(Ordering::Acquire);

        accounting.arm(200, CpuClockClass::Sched);

        assert!(!accounting.claim_nanosleep(stale, CpuClockClass::Virt));
        assert!(!accounting.check_cpu_nanosleep(0));
    }
}
