// SPDX-License-Identifier: GPL-2.0-only
//! Shared atomic freelist-pair tests.  These drive the production
//! `FreelistCounters::compare_exchange` operation directly with real threads.

#[allow(dead_code)]
mod rcu_fixture;

use rcu_fixture::Storage;
use slub::slabmem::{
    self, update_freelist_pair, FreelistCounters, FreelistRecord, FreelistSnapshot,
};
use std::sync::{Arc, Barrier};

const LIVE_PFN: u64 = 800;
const LIVE_OBJECTS: u32 = 16;

fn snap(freelist: u64, counters: u64) -> FreelistSnapshot {
    FreelistSnapshot { freelist, counters }
}

fn packed(inuse: u32, objects: u32) -> u64 {
    u64::from(inuse) | (u64::from(objects) << 16)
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

#[test]
fn record_conflict_returns_and_preserves_the_live_pair() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    slabmem::init_slab(&mut model, LIVE_PFN, 0, 0, LIVE_OBJECTS, 64, 32).unwrap();
    let record = FreelistRecord::from_model(&model, LIVE_PFN).unwrap();
    let initial = snap(u64::MAX, packed(0, LIVE_OBJECTS));
    let first = snap(1, packed(1, LIVE_OBJECTS));
    let second = snap(2, packed(2, LIVE_OBJECTS));

    assert_eq!(record.snapshot(), initial);
    assert_eq!(
        slabmem::compare_exchange_freelist(&model, LIVE_PFN, initial, first).unwrap(),
        Ok(())
    );
    assert_eq!(
        slabmem::compare_exchange_freelist(&model, LIVE_PFN, initial, second).unwrap(),
        Err(first)
    );
    assert_eq!(record.snapshot(), first);

    // Both the original model API and the shared record API observe the
    // same live record after the rejected stale update.
    assert_eq!(slabmem::objects(&model, LIVE_PFN).unwrap(), LIVE_OBJECTS);
    assert_eq!(slabmem::inuse(&model, LIVE_PFN).unwrap(), 1);
    assert_eq!(slabmem::freelist_head(&model, LIVE_PFN).unwrap(), 1);
    assert_eq!(
        slabmem::objects_record(&record, LIVE_PFN).unwrap(),
        LIVE_OBJECTS
    );
    assert_eq!(slabmem::inuse_record(&record, LIVE_PFN).unwrap(), 1);
    assert_eq!(slabmem::freelist_head_record(&record, LIVE_PFN).unwrap(), 1);
    assert!(!slabmem::frozen_record(&record, LIVE_PFN).unwrap());
    assert!(slabmem::objects_record(&record, LIVE_PFN + 1).is_err());
}

#[test]
fn record_readers_never_mix_generations() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    slabmem::init_slab(&mut model, LIVE_PFN, 0, 0, LIVE_OBJECTS, 64, 32).unwrap();
    let record = FreelistRecord::from_model(&model, LIVE_PFN).unwrap();
    let initial = record.snapshot();
    assert_eq!(initial, snap(u64::MAX, packed(0, LIVE_OBJECTS)));

    let model_ref = &model;
    let reader = record;
    let start = Arc::new(Barrier::new(2));
    std::thread::scope(|scope| {
        let writer_start = start.clone();
        scope.spawn(move || {
            writer_start.wait();
            let mut expected = initial;
            for generation in 1..=150u64 {
                let desired = snap(generation, packed(generation as u32, LIVE_OBJECTS));
                // There is only one pair writer.  Snapshot readers use a
                // zero-to-zero CAS and therefore cannot change this pair.
                assert_eq!(
                    slabmem::compare_exchange_freelist(model_ref, LIVE_PFN, expected, desired,)
                        .unwrap(),
                    Ok(())
                );
                expected = desired;
            }
        });
        start.wait();
        for _ in 0..500 {
            let value = reader.snapshot();
            let inuse = (value.counters & 0xffff) as u32;
            let objects = ((value.counters >> 16) & 0x7fff) as u32;
            assert_eq!(objects, LIVE_OBJECTS);
            if value.freelist == u64::MAX {
                assert_eq!(inuse, 0);
            } else {
                // A two-load reader can return generation i's freelist with
                // generation i-1's counters.  A pair transaction cannot.
                assert_eq!(value.freelist, u64::from(inuse));
            }

            // Exercise the production record-reader entry points on this
            // same live slab as well as the pair snapshot above.
            assert_eq!(
                slabmem::objects_record(&reader, LIVE_PFN).unwrap(),
                LIVE_OBJECTS
            );
            assert!(slabmem::inuse_record(&reader, LIVE_PFN).unwrap() <= 150);
            let head = slabmem::freelist_head_record(&reader, LIVE_PFN).unwrap();
            assert!(head == -1 || (1..=150).contains(&head));
            assert!(!slabmem::frozen_record(&reader, LIVE_PFN).unwrap());
        }
    });

    assert_eq!(record.snapshot(), snap(150, packed(150, LIVE_OBJECTS)));
}

#[test]
fn detach_caller_never_exposes_torn_pair() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    slabmem::init_slab(&mut model, LIVE_PFN, 0, 0, LIVE_OBJECTS, 64, 32).unwrap();
    slabmem::set_freelist_head(&mut model, LIVE_PFN, 3).unwrap();
    slabmem::set_inuse(&mut model, LIVE_PFN, 5).unwrap();
    let record = FreelistRecord::from_model(&model, LIVE_PFN).unwrap();
    let initial = record.snapshot();
    let final_pair = snap(u64::MAX, packed(LIVE_OBJECTS, LIVE_OBJECTS));
    assert_eq!(initial, snap(3, packed(5, LIVE_OBJECTS)));

    let model_ref = &model;
    let reader = record;
    let start = Arc::new(Barrier::new(2));
    std::thread::scope(|scope| {
        let writer_start = start.clone();
        let writer = scope.spawn(move || {
            writer_start.wait();
            let mut results = Vec::new();
            for _ in 0..150 {
                results.push(slabmem::freelist_detach(model_ref, LIVE_PFN).unwrap());
            }
            results
        });
        start.wait();
        for _ in 0..500 {
            let value = reader.snapshot();
            assert!(value == initial || value == final_pair, "{value:?}");
            assert_eq!(
                slabmem::objects_record(&reader, LIVE_PFN).unwrap(),
                LIVE_OBJECTS
            );
            let inuse = slabmem::inuse_record(&reader, LIVE_PFN).unwrap();
            assert!(inuse == 5 || inuse == LIVE_OBJECTS);
            let head = slabmem::freelist_head_record(&reader, LIVE_PFN).unwrap();
            assert!(head == 3 || head == -1);
        }

        let results = writer.join().unwrap();
        assert_eq!(results[0], (3, 11));
        assert!(results[1..].iter().all(|result| *result == (-1, 0)));
    });
    assert_eq!(record.snapshot(), final_pair);
}

#[test]
fn slab_membership_read_is_atomic_with_buddy_reset() {
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    slabmem::init_slab(&mut model, LIVE_PFN, 0, 0, LIVE_OBJECTS, 64, 32).unwrap();
    assert!(slabmem::is_slab(&model, LIVE_PFN));

    let model_ref = &model;
    let start = Arc::new(Barrier::new(2));
    let initial_read = Arc::new(Barrier::new(2));
    let reset_done = Arc::new(Barrier::new(2));
    std::thread::scope(|scope| {
        let writer_start = start.clone();
        let writer_initial_read = initial_read.clone();
        let writer_reset_done = reset_done.clone();
        scope.spawn(move || {
            writer_start.wait();
            writer_initial_read.wait();
            let page = model_ref.memmap.page(LIVE_PFN).unwrap();
            page.reset_mapcount();
            writer_reset_done.wait();
            for _ in 0..150 {
                page.reset_mapcount();
            }
        });
        start.wait();
        // The writer is waiting at initial_read, so this observes the live
        // slab before the reset.  The second barrier then guarantees the
        // reset has completed before the following observation.
        assert!(slabmem::is_slab(model_ref, LIVE_PFN));
        initial_read.wait();
        reset_done.wait();
        assert!(!slabmem::is_slab(model_ref, LIVE_PFN));
        for _ in 0..500 {
            let _ = slabmem::is_slab(model_ref, LIVE_PFN);
        }
    });

    // The reset is the buddy-free operation used by free_pages_prepare.
    // Atomic membership does not itself extend the slab's lifetime.
    assert!(!slabmem::is_slab(&model, LIVE_PFN));
}
