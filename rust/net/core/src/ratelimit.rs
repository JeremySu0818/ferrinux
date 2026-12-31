//! `lib/ratelimit.c` state transitions used by `net_ratelimit`.
//!
//! The state uses atomic trylock and token operations so host and payload
//! callers cannot silently share a torn interval or burst count.  The callback
//! is the deferred-reset notification seam: it runs at the same point as
//! `printk_deferred` in the pin and must not reenter the rate limiter.

use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};

pub const RATELIMIT_MSG_ON_RELEASE: u32 = 1;
pub const RATELIMIT_INITIALIZED: u32 = 1 << 1;

/// The deferred notification produced when an interval resets with suppressed
/// callbacks.  The payload owns the actual printk severity and console path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RateLimitEvent<'a> {
    CallbacksSuppressed { func: &'a [u8], missed: i32 },
}

struct LockGuard<'a> {
    lock: &'a AtomicBool,
}

impl Drop for LockGuard<'_> {
    fn drop(&mut self) {
        self.lock.store(false, Ordering::Release);
    }
}

/// `struct ratelimit_state` with interior atomic state.  `begin`, `flags`, and
/// the token count have the same roles as in the pinned C structure.
pub struct RatelimitState {
    lock: AtomicBool,
    interval: AtomicI32,
    burst: AtomicI32,
    n_left: AtomicI32,
    missed: AtomicI32,
    flags: AtomicU32,
    begin: AtomicU64,
}

impl RatelimitState {
    pub const fn new(interval: i32, burst: i32) -> Self {
        Self {
            lock: AtomicBool::new(false),
            interval: AtomicI32::new(interval),
            burst: AtomicI32::new(burst),
            n_left: AtomicI32::new(0),
            missed: AtomicI32::new(0),
            flags: AtomicU32::new(0),
            begin: AtomicU64::new(0),
        }
    }

    fn try_lock(&self) -> Option<LockGuard<'_>> {
        self.lock
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()?;
        Some(LockGuard { lock: &self.lock })
    }

    /// The C read-then-atomic-decrement token operation.  A stale positive
    /// read may make the count negative.  `fetch_sub` returns the previous
    /// value, so a strictly positive previous value is the permitted emit
    /// condition (the resulting count is nonnegative).
    fn take_token(&self) -> bool {
        if self.n_left.load(Ordering::Acquire) <= 0 {
            return false;
        }
        self.n_left.fetch_sub(1, Ordering::AcqRel) > 0
    }

    pub fn missed(&self) -> i32 {
        self.missed.load(Ordering::Acquire)
    }

    pub fn remaining(&self) -> i32 {
        self.n_left.load(Ordering::Acquire)
    }

    pub fn initialized(&self) -> bool {
        self.flags.load(Ordering::Acquire) & RATELIMIT_INITIALIZED != 0
    }

    pub fn set_flags(&self, flags: u32) {
        self.flags.store(flags, Ordering::Release);
    }

    /// `ratelimit_state_reset_interval`, including reinitialization on the
    /// next call and clearing the missed count while holding the state lock.
    pub fn reset_interval(&self, interval: i32) {
        let _guard = loop {
            if let Some(guard) = self.try_lock() {
                break guard;
            }
            core::hint::spin_loop();
        };
        self.interval.store(interval, Ordering::Release);
        self.flags
            .fetch_and(!RATELIMIT_INITIALIZED, Ordering::AcqRel);
        self.n_left
            .store(self.burst.load(Ordering::Acquire), Ordering::Release);
        self.missed.store(0, Ordering::Release);
    }

    /// `___ratelimit` with an explicit jiffies snapshot and deferred-event
    /// callback.  The callback is invoked before the lock is released, matching
    /// the reset warning's position in the pinned operation.
    pub fn ratelimit<'a>(
        &self,
        now: u64,
        func: &'a [u8],
        mut emit: impl FnMut(RateLimitEvent<'a>),
    ) -> bool {
        let interval = self.interval.load(Ordering::Acquire);
        let burst = self.burst.load(Ordering::Acquire);

        if interval <= 0 || burst <= 0 {
            let allowed = interval == 0 || burst > 0;
            // The pin checks the initialization/zero pair before attempting
            // the trylock; do not acquire a lock on that early exit.
            if self.flags.load(Ordering::Acquire) & RATELIMIT_INITIALIZED == 0
                || (interval == 0 && burst == 0)
            {
                if !allowed {
                    self.missed.fetch_add(1, Ordering::AcqRel);
                }
                return allowed;
            }
            let Some(guard) = self.try_lock() else {
                if !allowed {
                    self.missed.fetch_add(1, Ordering::AcqRel);
                }
                return allowed;
            };
            self.flags
                .fetch_and(!RATELIMIT_INITIALIZED, Ordering::AcqRel);
            drop(guard);
            if !allowed {
                self.missed.fetch_add(1, Ordering::AcqRel);
            }
            return allowed;
        }

        let Some(guard) = self.try_lock() else {
            let allowed = self.initialized() && self.take_token();
            if !allowed {
                self.missed.fetch_add(1, Ordering::AcqRel);
            }
            return allowed;
        };

        if !self.initialized() {
            self.begin.store(now, Ordering::Release);
            self.flags.fetch_or(RATELIMIT_INITIALIZED, Ordering::AcqRel);
            self.n_left.store(burst, Ordering::Release);
        }

        let begin = self.begin.load(Ordering::Acquire);
        let deadline = begin.wrapping_add(interval as u64);
        if time_timer::time_after(now as i64, deadline as i64) {
            self.n_left.store(burst, Ordering::Release);
            self.begin.store(now, Ordering::Release);
            if self.flags.load(Ordering::Acquire) & RATELIMIT_MSG_ON_RELEASE == 0 {
                let missed = self.missed.swap(0, Ordering::AcqRel);
                if missed != 0 {
                    emit(RateLimitEvent::CallbacksSuppressed { func, missed });
                }
            }
        }

        let allowed = self.take_token();
        drop(guard);
        if !allowed {
            self.missed.fetch_add(1, Ordering::AcqRel);
        }
        allowed
    }
}

/// `DEFINE_RATELIMIT_STATE(net_ratelimit_state, 5 * HZ, 10)`.
pub static NET_RATELIMIT_STATE: RatelimitState =
    RatelimitState::new(5 * time_timer::CONFIG_HZ as i32, 10);

/// `net_ratelimit()` over the process-wide state.
pub fn net_ratelimit<'a>(now: u64, emit: impl FnMut(RateLimitEvent<'a>)) -> bool {
    NET_RATELIMIT_STATE.ratelimit(now, b"net_ratelimit", emit)
}
