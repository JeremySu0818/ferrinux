// SPDX-License-Identifier: GPL-2.0-only

use core::ffi::CStr;
use resource::{
    ResourceRec, ResourceTree, EXTERNAL_RID_BASE, IORESOURCE_BUSY, IORESOURCE_MEM, IORES_DESC_NONE,
    NIL,
};

fn external_records(len: usize) -> &'static mut [ResourceRec] {
    Box::leak(vec![ResourceRec::new(); len].into_boxed_slice())
}

#[test]
fn external_records_are_live_tree_objects() {
    let mut tree = ResourceTree::NEW;
    let records = external_records(2);
    let records_ptr = records.as_mut_ptr();
    assert!(tree.slots.attach_external(records));
    let root = tree.new_resource(0, u64::MAX, b"root", IORESOURCE_MEM, IORES_DESC_NONE);
    let first = EXTERNAL_RID_BASE;
    {
        let rec = &mut tree.slots[first];
        *rec = ResourceRec::new();
        rec.start = 0x1800;
        rec.end = 0x1fff;
        rec.flags = IORESOURCE_MEM | IORESOURCE_BUSY;
    }
    tree.set_name_cstr(first, c"first");
    assert_eq!(tree.insert_resource(root, first), 0);
    assert_eq!(unsafe { &*records_ptr }.parent as resource::Rid, root);

    let second = first + 1;
    {
        let rec = &mut tree.slots[second];
        *rec = ResourceRec::new();
        rec.start = 0x1000;
        rec.end = 0x2fff;
        rec.flags = IORESOURCE_MEM | IORESOURCE_BUSY;
    }
    tree.set_name_cstr(second, c"second");
    assert_eq!(tree.insert_resource(root, second), 0);
    assert_eq!(unsafe { &*records_ptr }.parent as resource::Rid, second);
    assert_eq!(
        unsafe { &*records_ptr.add(1) }.parent as resource::Rid,
        root
    );
    assert_eq!(tree.child(root), second);
    assert_eq!(tree.child(second), first);
    assert_eq!(tree.parent(first), second);
    assert_eq!(tree.parent(second), root);

    tree.free_resource(first);
    assert!(tree.slot(first).is_none());
    assert_eq!(unsafe { &*records_ptr }.parent as resource::Rid, NIL);
}

#[test]
fn external_attachment_rejects_duplicate_registration() {
    let mut tree = ResourceTree::NEW;
    let records = external_records(1);
    assert!(tree.slots.attach_external(records));
    assert!(!tree.slots.attach_external(external_records(1)));

    let mut empty = ResourceTree::NEW;
    assert!(empty.slots.attach_external(external_records(0)));
    assert_eq!(empty.used_count(), 0);
    assert!(empty.slot(EXTERNAL_RID_BASE).is_none());
}

#[test]
fn multiple_external_regions_keep_independent_live_records() {
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"root", IORESOURCE_MEM, IORES_DESC_NONE);
    let first = external_records(1);
    let first_ptr = first.as_mut_ptr();
    assert!(tree.slots.attach_external(first));
    let second = external_records(1);
    let second_ptr = second.as_mut_ptr();
    assert!(tree.slots.attach_external_at(second, EXTERNAL_RID_BASE + 1));

    for (rid, start, name) in [
        (EXTERNAL_RID_BASE, 0x1000, &b"first\0"[..]),
        (EXTERNAL_RID_BASE + 1, 0x2000, &b"second\0"[..]),
    ] {
        let rec = &mut tree.slots[rid];
        *rec = ResourceRec::new();
        rec.start = start;
        rec.end = start + 0xff;
        rec.flags = IORESOURCE_MEM | IORESOURCE_BUSY;
        tree.set_name_cstr(rid, CStr::from_bytes_with_nul(name).unwrap());
        assert_eq!(tree.insert_resource(root, rid), 0);
    }
    assert_eq!(unsafe { &*first_ptr }.parent as resource::Rid, root);
    assert_eq!(unsafe { &*second_ptr }.parent as resource::Rid, root);
    assert_eq!(tree.name(EXTERNAL_RID_BASE), b"first");
    assert_eq!(tree.name(EXTERNAL_RID_BASE + 1), b"second");
    assert_eq!(tree.used_count(), 3);

    let overlap = external_records(1);
    assert!(!tree.slots.attach_external_at(overlap, EXTERNAL_RID_BASE));
}

#[test]
fn external_attachment_rejects_nil_and_unrepresentable_rids() {
    let mut tree = ResourceTree::NEW;
    assert!(!tree.slots.attach_external_at(external_records(1), NIL));
    assert!(!tree.slots.attach_external_at(external_records(0), NIL));
    assert!(!tree.slots.attach_external_at(external_records(2), NIL - 1));
    assert!(tree.slots.attach_external_at(external_records(1), NIL - 1));
    assert!(tree.has_external_region(NIL - 1, 1));
}

#[test]
fn external_record_storage_has_the_pinned_x86_64_layout() {
    assert_eq!(core::mem::size_of::<ResourceRec>(), 64);
    assert_eq!(core::mem::align_of::<ResourceRec>(), 8);
    assert_eq!(core::mem::offset_of!(ResourceRec, start), 0);
    assert_eq!(core::mem::offset_of!(ResourceRec, end), 8);
    assert_eq!(core::mem::offset_of!(ResourceRec, flags), 24);
    assert_eq!(core::mem::offset_of!(ResourceRec, desc), 32);
    assert_eq!(core::mem::offset_of!(ResourceRec, parent), 40);
    assert_eq!(core::mem::offset_of!(ResourceRec, sibling), 48);
    assert_eq!(core::mem::offset_of!(ResourceRec, child), 56);
}
