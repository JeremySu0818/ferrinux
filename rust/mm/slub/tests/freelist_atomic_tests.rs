// SPDX-License-Identifier: GPL-2.0-only
//! Shared atomic freelist-pair tests.  These drive the production
//! `FreelistCounters::compare_exchange` operation directly with real threads.

use slub::slabmem::{update_freelist_pair, FreelistCounters, FreelistSnapshot};
use std::sync::Arc;

fn snap(freelist: u64, counters: u64) -> FreelistSnapshot {
    FreelistSnapshot { freelist, counters }
}

#[test]
fn conflict_returns_the_observed_pair() {
    let pair = FreelistCounters::new(7, 11);
    assert_eq!(pair.compare_exchange(snap(7, 11), snap(8, 12)), Ok(()));
    assert_eq!(pair.snapshot(), snap(8, 12));
    assert_eq!(
        pair.compare_exchange(snap(7, 11), snap(9, 13)),
        Err(snap(8, 12))
    );
    assert_eq!(pair.snapshot(), snap(8, 12));
}

#[test]
fn contended_pair_has_exactly_one_winner() {
    let pair = Arc::new(FreelistCounters::new(0, 0));
    let expected = pair.snapshot();
    let mut threads = Vec::new();
    for i in 0..8u64 {
        let pair = pair.clone();
        threads.push(std::thread::spawn(move || {
            pair.compare_exchange(expected, snap(i + 1, i + 0x1000))
        }));
    }

    let mut winners = Vec::new();
    for thread in threads {
        if thread.join().unwrap().is_ok() {
            winners.push(());
        }
    }
    assert_eq!(winners.len(), 1);
    let final_pair = pair.snapshot();
    assert!((1..=8).contains(&final_pair.freelist));
    assert_eq!(final_pair.counters, final_pair.freelist + 0x0fff);
}

#[test]
fn update_pair_retries_with_fresh_snapshots() {
    let pair = Arc::new(FreelistCounters::new(0, 0));
    let mut threads = Vec::new();
    for _ in 0..2 {
        let pair = pair.clone();
        threads.push(std::thread::spawn(move || {
            update_freelist_pair(&pair, |old| {
                Ok::<_, ()>(snap(old.freelist + 1, old.counters + 1))
            })
        }));
    }

    let mut previous = Vec::new();
    for thread in threads {
        previous.push(thread.join().unwrap().unwrap());
    }
    previous.sort_by_key(|snapshot| snapshot.freelist);
    assert_eq!(previous, vec![snap(0, 0), snap(1, 1)]);
    assert_eq!(pair.snapshot(), snap(2, 2));
}

#[test]
fn concurrent_snapshots_never_mix_generations() {
    let pair = Arc::new(FreelistCounters::new(0, 0));
    let writer = pair.clone();
    let thread = std::thread::spawn(move || {
        for i in 0..150 {
            writer
                .compare_exchange(snap(i, i), snap(i + 1, i + 1))
                .unwrap();
        }
    });
    for _ in 0..500 {
        let value = pair.snapshot();
        assert_eq!(value.freelist, value.counters);
    }
    thread.join().unwrap();
    assert_eq!(pair.snapshot(), snap(150, 150));
}
