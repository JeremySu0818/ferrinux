// SPDX-License-Identifier: GPL-2.0-only
// Copyright (C) 2010 Red Hat, Inc., Peter Zijlstra
//! Local non-lazy irq_work flags (kernel/irq_work.c:57-70,201-233).
//! The per-CPU owner supplies the work list and serializes delivery.
#![no_std]
#![forbid(unsafe_code)]

#[cfg(test)]
extern crate std;

use core::sync::atomic::{fence, AtomicU32, Ordering};

// include/linux/smp_types.h
const PENDING: u32 = 1;
const BUSY: u32 = 2;
const CSD_TYPE_IRQ_WORK: u32 = 0x20;

#[derive(Debug, Default)]
pub struct IrqWork(AtomicU32);

impl IrqWork {
    pub const fn new() -> Self {
        Self(AtomicU32::new(0))
    }

    /// Only the first claim publishes work on the CPU's raised list.
    pub fn claim(&self) -> bool {
        self.0
            .fetch_or(PENDING | BUSY | CSD_TYPE_IRQ_WORK, Ordering::SeqCst)
            & PENDING
            == 0
    }

    pub fn pending(&self) -> bool {
        self.0.load(Ordering::Acquire) & PENDING != 0
    }
    pub fn busy(&self) -> bool {
        self.0.load(Ordering::Acquire) & BUSY != 0
    }

    /// Atomically detach the pending entry for one local consumer.  New
    /// claims can schedule a later execution while this one is busy.  The
    /// CAS makes the ownership transition safe for shared flag access; the
    /// per-CPU work list still has exactly one delivery owner.
    pub fn begin(&self) -> bool {
        let mut flags = self.0.load(Ordering::Relaxed);
        loop {
            if flags & PENDING == 0 {
                return false;
            }
            match self.0.compare_exchange(
                flags,
                flags & !PENDING,
                Ordering::SeqCst,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    fence(Ordering::SeqCst);
                    return true;
                }
                Err(actual) => flags = actual,
            }
        }
    }

    /// Preserve a concurrent re-claim. Only the running owner completes.
    pub fn finish(&self) {
        let _ = self.0.compare_exchange(
            CSD_TYPE_IRQ_WORK | BUSY,
            CSD_TYPE_IRQ_WORK,
            Ordering::SeqCst,
            Ordering::SeqCst,
        );
    }
}

#[test]
fn coalesce_and_reclaim_during_callback() {
    let work = IrqWork::new();
    assert!(!work.begin());
    assert!(work.claim());
    assert!(!work.claim());
    assert!(work.begin());
    assert!(work.busy() && !work.pending());
    assert!(work.claim());
    work.finish();
    assert!(work.busy() && work.pending());
    assert!(work.begin());
    work.finish();
    assert!(!work.busy() && !work.pending());
}

#[cfg(test)]
use std::sync::{Arc, Barrier};
#[cfg(test)]
use std::vec::Vec;

#[test]
fn shared_claim_has_one_publisher() {
    let work = Arc::new(IrqWork::new());
    let mut threads = Vec::new();
    for _ in 0..8 {
        let work = work.clone();
        threads.push(std::thread::spawn(move || work.claim()));
    }
    let winners = threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .filter(|winner| *winner)
        .count();
    assert_eq!(winners, 1);
    assert!(work.pending() && work.busy());
    assert!(work.begin());
    work.finish();
    assert!(!work.pending() && !work.busy());
}

#[test]
fn shared_begin_has_exactly_one_consumer() {
    let work = Arc::new(IrqWork::new());
    assert!(work.claim());
    let mut threads = Vec::new();
    for _ in 0..4 {
        let work = work.clone();
        threads.push(std::thread::spawn(move || work.begin()));
    }
    let winners = threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .filter(|winner| *winner)
        .count();
    assert_eq!(winners, 1);
    work.finish();
    assert!(!work.pending() && !work.busy());
}

#[test]
fn shared_reclaim_is_preserved_until_next_delivery() {
    let work = Arc::new(IrqWork::new());
    assert!(work.claim());
    assert!(work.begin());

    let claimed = Arc::new(Barrier::new(2));
    let claimer = work.clone();
    let thread_claimed = claimed.clone();
    let thread = std::thread::spawn(move || {
        assert!(claimer.claim());
        thread_claimed.wait();
    });
    claimed.wait();
    work.finish();
    thread.join().unwrap();
    assert!(work.busy() && work.pending());

    assert!(work.begin());
    work.finish();
    assert!(!work.busy() && !work.pending());
}
