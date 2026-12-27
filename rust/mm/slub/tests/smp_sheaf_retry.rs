// SPDX-License-Identifier: GPL-2.0-only
//! Exercise the queue handoff independently of the allocator page fixtures.

use slub::defer::{DeferredWork, DEFER_QUEUE_CAP};
use slub::slab::SlabError;

#[test]
fn retry_keeps_detached_tail_and_a_full_new_batch() {
    let work = DeferredWork::new();
    work.llist_add_sheaf(0, 1).unwrap();
    work.llist_add_sheaf(0, 2).unwrap();
    assert!(work.begin_delivery());
    assert_eq!(work.take_sheaf_for_delivery(), Some((0, 2)));

    // The first RCU handoff has not completed. A producer can fill the
    // entire next list without displacing either of the detached entries.
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for id in 0..DEFER_QUEUE_CAP as u32 {
                assert_eq!(work.llist_add_sheaf(1, id), Ok(id == 0));
            }
            assert_eq!(
                work.llist_add_sheaf(1, u32::MAX),
                Err(SlabError::SheafDeferQueueOverflow)
            );
        });
        assert!(!work.begin_delivery());
    });
    assert_eq!(work.sheaf_pending_len(), DEFER_QUEUE_CAP + 2);
    work.rearm_delivery();
    work.finish_delivery();

    assert!(work.begin_delivery());
    for id in [2, 1] {
        assert_eq!(work.take_sheaf_for_delivery(), Some((0, id)));
        work.finish_sheaf_delivery();
    }
    assert_eq!(work.take_sheaf_for_delivery(), None);
    work.finish_delivery();

    assert!(work.begin_delivery());
    for id in (0..DEFER_QUEUE_CAP as u32).rev() {
        assert_eq!(work.take_sheaf_for_delivery(), Some((1, id)));
        work.finish_sheaf_delivery();
    }
    assert_eq!(work.take_sheaf_for_delivery(), None);
    work.finish_delivery();
    assert_eq!(work.sheaf_pending_len(), 0);
    assert!(!work.irq_work_queued());
}
