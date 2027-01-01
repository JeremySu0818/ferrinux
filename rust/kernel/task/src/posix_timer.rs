//! Bounded POSIX CPU-timer state for the init task.
//!
//! This module implements timer identity and deadline/interval bookkeeping for
//! `SIGEV_NONE` CPU timers. It deliberately has no signal queue or delivery
//! producer. The store owns its timer records dynamically and never reuses an
//! ID until the allocator wraps.

use alloc::vec::Vec;

use super::CpuClockClass;

const INT_MAX_U32: u32 = i32::MAX as u32;

/// One timer's interval and remaining value in nanoseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PosixTimerSpec {
    pub interval_ns: u64,
    pub value_ns: u64,
}

#[derive(Debug)]
struct PosixTimer {
    id: u32,
    class: CpuClockClass,
    interval_ns: u64,
    expires_ns: u64,
    overrun: i64,
    overrun_last: i32,
}

/// Dynamically owned POSIX timer records and the next ID allocator.
#[derive(Debug)]
pub struct PosixTimerStore {
    timers: Vec<PosixTimer>,
    next_id: u32,
}

impl PosixTimerStore {
    pub const fn new() -> Self {
        Self {
            timers: Vec::new(),
            next_id: 0,
        }
    }

    /// Allocate a timer ID and insert a disarmed record. IDs start at zero and
    /// advance with the same positive-int mask as the pinned allocator.
    pub fn alloc(&mut self, class: CpuClockClass) -> Option<u32> {
        // Linux allocates the timer before consuming an ID. The syscall
        // translates allocation failure to EAGAIN.
        self.timers.try_reserve(1).ok()?;
        let start = self.next_id;
        loop {
            let id = self.next_id;
            self.next_id = self.next_id.wrapping_add(1) & INT_MAX_U32;
            if !self.timers.iter().any(|timer| timer.id == id) {
                self.timers.push(PosixTimer {
                    id,
                    class,
                    interval_ns: 0,
                    expires_ns: 0,
                    overrun: -1,
                    overrun_last: 0,
                });
                return Some(id);
            }
            if self.next_id == start {
                return None;
            }
        }
    }

    /// Remove a timer by ID. Deletion does not reset the ID allocator.
    pub fn remove(&mut self, id: u32) -> bool {
        let Some(index) = self.timers.iter().position(|timer| timer.id == id) else {
            return false;
        };
        self.timers.remove(index);
        true
    }

    /// Return the clock class used to sample this timer at a later caller.
    pub fn class(&self, id: u32) -> Option<CpuClockClass> {
        self.timers
            .iter()
            .find(|timer| timer.id == id)
            .map(|timer| timer.class)
    }

    /// Set a timer and return its previous interval/remaining value. A zero
    /// value disarms the timer and clears its interval, as in the pinned CPU
    /// timer-set path. `sample_now` is the selected CPU-clock sample.
    pub fn set(
        &mut self,
        id: u32,
        interval_ns: u64,
        value_ns: u64,
        absolute: bool,
        sample_now: u64,
    ) -> Option<PosixTimerSpec> {
        let timer = self.get_mut(id)?;
        let old_interval = timer.interval_ns;
        let old_value = Self::sample(timer, sample_now);
        let new_expires = if value_ns == 0 {
            0
        } else if absolute {
            value_ns
        } else {
            sample_now.wrapping_add(value_ns)
        };
        timer.interval_ns = if value_ns == 0 { 0 } else { interval_ns };
        timer.expires_ns = new_expires;
        timer.overrun = -1;
        timer.overrun_last = 0;
        Some(PosixTimerSpec {
            interval_ns: old_interval,
            value_ns: old_value,
        })
    }

    /// Sample a timer without delivering a signal. Interval timers advance
    /// their expiry using the pinned bump algorithm before reporting the
    /// remaining value.
    pub fn get(&mut self, id: u32, sample_now: u64) -> Option<PosixTimerSpec> {
        let timer = self.get_mut(id)?;
        let value_ns = Self::sample(timer, sample_now);
        Some(PosixTimerSpec {
            interval_ns: timer.interval_ns,
            value_ns,
        })
    }

    /// Return the last delivered overrun count. SIGEV_NONE has no delivery,
    /// so this remains zero after creation and after each set operation.
    pub fn overrun(&self, id: u32) -> Option<i32> {
        self.timers
            .iter()
            .find(|timer| timer.id == id)
            .map(|timer| timer.overrun_last)
    }

    fn get_mut(&mut self, id: u32) -> Option<&mut PosixTimer> {
        self.timers.iter_mut().find(|timer| timer.id == id)
    }

    fn sample(timer: &mut PosixTimer, now: u64) -> u64 {
        if timer.expires_ns == 0 {
            return 0;
        }
        Self::bump(timer, now);
        if now < timer.expires_ns {
            timer.expires_ns.saturating_sub(now)
        } else {
            0
        }
    }

    /// `bump_cpu_timer`: advance an interval expiry with the pinned doubling
    /// and binary decrement sequence. The wrapping shifts also bound the
    /// pathological full-width cases without an unbounded loop.
    fn bump(timer: &mut PosixTimer, now: u64) {
        if timer.interval_ns == 0 || now < timer.expires_ns {
            return;
        }
        let mut incr = timer.interval_ns;
        let mut delta = now.wrapping_add(incr).wrapping_sub(timer.expires_ns);
        let mut i = 0u32;
        while incr != 0 && incr < delta.wrapping_sub(incr) {
            incr = incr.wrapping_shl(1);
            i = i.wrapping_add(1);
        }
        loop {
            if delta >= incr {
                timer.expires_ns = timer.expires_ns.wrapping_add(incr);
                timer.overrun = timer.overrun.wrapping_add(1i64.wrapping_shl(i));
                delta -= incr;
            }
            if i == 0 {
                break;
            }
            i -= 1;
            incr >>= 1;
        }
    }
}

impl Default for PosixTimerStore {
    fn default() -> Self {
        Self::new()
    }
}
