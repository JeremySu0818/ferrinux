// SPDX-License-Identifier: GPL-2.0-only
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use kobject::{KobjectTable, NAME_MAX, NIL};

thread_local! {
    static ALLOCATION_COUNTDOWN: Cell<usize> = const { Cell::new(usize::MAX) };
}

struct FailAllocation;

#[global_allocator]
static ALLOCATOR: FailAllocation = FailAllocation;

unsafe impl GlobalAlloc for FailAllocation {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let remaining = ALLOCATION_COUNTDOWN.with(|count| count.get());
        if remaining == 0 {
            return core::ptr::null_mut();
        }
        if remaining != usize::MAX {
            ALLOCATION_COUNTDOWN.with(|count| count.set(remaining - 1));
        }
        // SAFETY: the system allocator receives the original layout.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the pointer and layout came from the system allocator.
        unsafe { System.dealloc(ptr, layout) }
    }
}

struct FailAfter;

impl FailAfter {
    fn arm(fail_on: usize) -> Self {
        ALLOCATION_COUNTDOWN.with(|count| count.set(fail_on));
        Self
    }
}

impl Drop for FailAfter {
    fn drop(&mut self) {
        ALLOCATION_COUNTDOWN.with(|count| count.set(usize::MAX));
    }
}

fn table_with_parent_target() -> (KobjectTable, u32, u32) {
    let mut table = KobjectTable::NEW;
    let parent = table.kobject_create_and_add(b"parent", NIL);
    let target = table.kobject_create_and_add(b"target", NIL);
    (table, parent, target)
}

#[test]
fn long_link_name_is_preserved_and_reused() {
    let (mut table, parent, target) = table_with_parent_target();
    let name = [b'x'; 300];

    assert_eq!(table.sysfs_create_link(parent, target, &name), 0);
    assert_eq!(table.nlinks, 1);
    let rec = table.links_of(parent).next().unwrap();
    assert_eq!(rec.name_bytes(), name.as_slice());
    assert_eq!(table.sysfs_create_link(parent, target, &name), -17);
    assert_eq!(table.nlinks, 1);

    table.sysfs_remove_link(parent, &name);
    assert_eq!(table.nlinks, 0);
    let replacement = [b'y'; 300];
    assert_eq!(table.sysfs_create_link(parent, target, &replacement), 0);
    let rec = table.links_of(parent).next().unwrap();
    assert_eq!(rec.name_bytes(), replacement.as_slice());
    table.sysfs_remove_link(parent, &replacement);
    assert_eq!(table.nlinks, 0);
}

#[test]
fn allocation_failures_do_not_publish_partial_links() {
    for fail_on in [0, 1] {
        let (mut table, parent, target) = table_with_parent_target();
        let name = [b'x'; NAME_MAX + 1];
        let rc = {
            let _failure = FailAfter::arm(fail_on);
            table.sysfs_create_link(parent, target, &name)
        };
        assert_eq!(rc, -12);
        assert_eq!(table.nlinks, 0);

        assert_eq!(table.sysfs_create_link(parent, target, &name), 0);
        assert_eq!(table.nlinks, 1);
        let rec = table.links_of(parent).next().unwrap();
        assert_eq!(rec.name_bytes(), name.as_slice());
        table.sysfs_remove_link(parent, &name);
        assert_eq!(table.nlinks, 0);
    }
}
