// SPDX-License-Identifier: GPL-2.0-only
//! Atomic page-refcount representation and shared-access regressions.

use buddy::PageObj;
use std::sync::{Arc, Barrier};

#[test]
fn shared_refcount_access_is_atomic_without_layout_change() {
    assert_eq!(core::mem::size_of::<PageObj>(), 64);
    assert_eq!(core::mem::offset_of!(PageObj, ref_count), 52);
    assert_eq!(core::mem::size_of_val(&PageObj::default().ref_count), 4);

    let mut page = PageObj::default();
    page.init_single_page(0, 0, 0, 0x1000);
    assert_eq!(page.ref_count(), 1);
    let page = Arc::new(page);
    // The raw setter accepts the pin's complete signed-int domain.  This is
    // a representation test, not permission for an invalid refcount protocol.
    for value in [i32::MIN, -1, 0, 1, i32::MAX] {
        page.set_ref_count(value);
        assert_eq!(page.ref_count(), value);
    }
    // Both pin operations are available through a shared page reference.
    page.init_ref_count();

    let writer = page.clone();
    let start = Arc::new(Barrier::new(2));
    std::thread::scope(|scope| {
        let writer_start = start.clone();
        scope.spawn(move || {
            writer_start.wait();
            for value in 0..150i32 {
                writer.set_ref_count(value);
            }
        });
        start.wait();
        for _ in 0..500 {
            let observed = page.ref_count();
            assert!(observed < 150, "unexpected refcount {observed}");
        }
    });

    assert_eq!(page.ref_count(), 149);
}
