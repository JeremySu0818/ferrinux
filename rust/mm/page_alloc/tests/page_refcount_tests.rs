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

#[test]
fn refcount_rmw_and_freeze_transitions() {
    let page = Arc::new(PageObj::default());
    page.set_ref_count(1000);
    let start = Arc::new(Barrier::new(5));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let page = page.clone();
            let start = start.clone();
            scope.spawn(move || {
                start.wait();
                for _ in 0..1000 {
                    page.page_ref_inc();
                    page.page_ref_dec();
                }
            });
        }
        start.wait();
    });
    assert_eq!(page.ref_count(), 1000);

    assert!(page.page_ref_freeze(1000));
    assert_eq!(page.ref_count(), 0);
    assert!(!page.page_ref_freeze(1000));
    page.page_ref_unfreeze(1000).unwrap();
    assert_eq!(page.ref_count(), 1000);
    assert_eq!(
        page.page_ref_unfreeze(0),
        Err(buddy::ObjError::RefCountUnfreeze {
            current: 1000,
            count: 0,
        })
    );
    assert_eq!(page.ref_count(), 1000);
    assert_eq!(
        page.page_ref_unfreeze(1001),
        Err(buddy::ObjError::RefCountUnfreeze {
            current: 1000,
            count: 1001,
        })
    );
    assert_eq!(page.ref_count(), 1000);
}

#[test]
fn conditional_refcount_increment_is_atomic() {
    let page = Arc::new(PageObj::default());
    page.set_ref_count(1);
    let start = Arc::new(Barrier::new(5));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let page = page.clone();
            let start = start.clone();
            scope.spawn(move || {
                start.wait();
                for _ in 0..250 {
                    assert!(page.page_ref_add_unless_zero(1));
                }
            });
        }
        start.wait();
    });
    assert_eq!(page.ref_count(), 1001);

    page.set_ref_count(0);
    assert!(!page.get_page_unless_zero());
    assert_eq!(page.ref_count(), 0);
}

#[test]
fn invalid_refcount_transitions_preserve_the_word() {
    let mut page = PageObj::default();
    page.set_ref_count(2);
    assert!(!page.put_page_testzero().unwrap());
    assert_eq!(page.ref_count(), 1);
    assert!(page.put_page_testzero().unwrap());
    assert_eq!(page.ref_count(), 0);
    assert_eq!(
        page.put_page_testzero(),
        Err(buddy::ObjError::RefCountUnderflow)
    );
    assert_eq!(page.ref_count(), 0);

    page.set_ref_count(1);
    assert_eq!(
        page.set_page_refcounted(),
        Err(buddy::ObjError::RefCountAlreadyNonzero(1))
    );
    assert_eq!(page.ref_count(), 1);
    page.set_ref_count(0);
    page.next = 1;
    assert_eq!(
        page.set_page_refcounted(),
        Err(buddy::ObjError::RefCountedOnTail)
    );
    assert_eq!(page.ref_count(), 0);
}

#[test]
fn final_put_observes_previous_owners_writes() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let page = PageObj::default();
    page.set_ref_count(2);
    let writes = [AtomicUsize::new(0), AtomicUsize::new(0)];
    std::thread::scope(|scope| {
        for owner in 0..2 {
            let (page, writes) = (&page, &writes);
            scope.spawn(move || {
                writes[owner].store(owner + 1, Ordering::Relaxed);
                if page.put_page_testzero().unwrap() {
                    let other = 1 - owner;
                    assert_eq!(writes[other].load(Ordering::Relaxed), other + 1);
                }
            });
        }
    });
    assert_eq!(page.ref_count(), 0);
}
