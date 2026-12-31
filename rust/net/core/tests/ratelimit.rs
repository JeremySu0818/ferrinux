// SPDX-License-Identifier: GPL-2.0-only
use net_core::ratelimit::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;

#[test]
fn burst_expiry_reset_and_notification() {
    let state = RatelimitState::new(5, 10);
    for _ in 0..10 {
        assert!(state.ratelimit(0, b"test", |_| {}));
    }
    assert!(!state.ratelimit(0, b"test", |_| {}));
    assert_eq!(state.missed(), 1);

    let mut events = Vec::new();
    assert!(state.ratelimit(6, b"test", |event| events.push(event)));
    assert_eq!(
        events,
        vec![RateLimitEvent::CallbacksSuppressed {
            func: b"test",
            missed: 1,
        }]
    );
    assert_eq!(state.missed(), 0);
    assert_eq!(state.remaining(), 9);
}

#[test]
fn disabled_states_keep_their_distinct_results() {
    let unlimited = RatelimitState::new(0, 10);
    assert!(unlimited.ratelimit(0, b"test", |_| {}));
    assert!(!unlimited.initialized());
    assert_eq!(unlimited.missed(), 0);

    let stopped = RatelimitState::new(5, 0);
    assert!(!stopped.ratelimit(0, b"test", |_| {}));
    assert_eq!(stopped.missed(), 1);
}

#[test]
fn concurrent_callers_cannot_overrun_the_burst() {
    const CALLERS: usize = 16;
    let state = Arc::new(RatelimitState::new(5000, 10));
    let barrier = Arc::new(Barrier::new(CALLERS));
    let allowed = Arc::new(AtomicUsize::new(0));
    let mut threads = Vec::new();
    for _ in 0..CALLERS {
        let state = Arc::clone(&state);
        let barrier = Arc::clone(&barrier);
        let allowed = Arc::clone(&allowed);
        threads.push(thread::spawn(move || {
            barrier.wait();
            if state.ratelimit(0, b"test", |_| {}) {
                allowed.fetch_add(1, Ordering::AcqRel);
            }
        }));
    }
    for thread in threads {
        thread.join().unwrap();
    }
    assert_eq!(allowed.load(Ordering::Acquire), 10);
    assert_eq!(state.missed(), 6);
}
