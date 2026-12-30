// SPDX-License-Identifier: GPL-2.0-only
//! Ownership checks for deferred per-CPU object and sheaf delivery.

use slub::defer::DeferredWork;

#[test]
fn object_finish_requires_a_claimed_entry() {
    let work = DeferredWork::new();
    work.llist_add(0, 42).unwrap();
    assert!(work.begin_delivery());
    work.begin_object_batch();

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        work.finish_object_delivery();
    }));
    assert!(result.is_err(), "an unclaimed object was retired");
    assert_eq!(work.pending_len(), 1);
    assert_eq!(work.take_object_for_delivery(), Some((0, 42)));
    work.finish_object_delivery();
    assert_eq!(work.pending_len(), 0);
    work.finish_delivery();
}

#[test]
fn sheaf_finish_requires_a_claimed_entry() {
    let work = DeferredWork::new();
    work.llist_add_sheaf(0, 1).unwrap();
    work.llist_add_sheaf(0, 2).unwrap();
    assert!(work.begin_delivery());
    assert_eq!(work.take_sheaf_for_delivery(), Some((0, 2)));
    work.finish_sheaf_delivery();

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        work.finish_sheaf_delivery();
    }));
    assert!(result.is_err(), "an unclaimed sheaf was retired");
    assert_eq!(work.sheaf_pending_len(), 1);
    assert_eq!(work.take_sheaf_for_delivery(), Some((0, 1)));
    work.finish_sheaf_delivery();
    assert_eq!(work.sheaf_pending_len(), 0);
    assert!(work.take_sheaf_for_delivery().is_none());
    work.finish_delivery();
}

#[test]
fn failed_owner_cannot_leave_a_claim_for_the_next_delivery() {
    let work = DeferredWork::new();
    work.llist_add(1, 2).unwrap();
    work.llist_add_sheaf(3, 4).unwrap();
    assert!(work.begin_delivery());
    work.begin_object_batch();
    assert_eq!(work.take_object_for_delivery(), Some((1, 2)));
    assert_eq!(work.take_sheaf_for_delivery(), Some((3, 4)));
    work.rearm_delivery();
    work.finish_irq_work();
    work.release_delivery();
    assert!(work.begin_delivery());
    work.begin_object_batch();
    for finish in [
        DeferredWork::finish_object_delivery,
        DeferredWork::finish_sheaf_delivery,
    ] {
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| finish(&work))).is_err());
    }
    assert_eq!(work.take_object_for_delivery(), Some((1, 2)));
    work.finish_object_delivery();
    assert_eq!(work.take_sheaf_for_delivery(), Some((3, 4)));
    work.finish_sheaf_delivery();
    work.finish_delivery();
}
