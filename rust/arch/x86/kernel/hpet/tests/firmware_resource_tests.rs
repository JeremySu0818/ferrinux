// SPDX-License-Identifier: GPL-2.0-only

use resource::{ResourceRec, ResourceTree, Rid, EXTERNAL_RID_BASE, IORESOURCE_MEM, NIL};
use x86_hpet::firmware_resource::{
    format_name, initialize_live, insert_resource, HPET_RESOURCE_BYTES, HPET_RESOURCE_NAME_SIZE,
    HPET_RESOURCE_RANGE_SIZE,
};

#[repr(align(64))]
struct HpetAllocation([u8; HPET_RESOURCE_BYTES as usize]);

/// Allocate the exact C extent: a 64-byte record followed immediately by the
/// nine-byte name.  Leaking it gives the tree the same boot-lifetime ownership
/// as the payload's memblock reservation.
fn allocation() -> &'static mut HpetAllocation {
    Box::leak(Box::new(HpetAllocation([0; HPET_RESOURCE_BYTES as usize])))
}

fn attach_hpet(tree: &mut ResourceTree, base: Rid, address: u64, sequence: u8) -> *mut ResourceRec {
    let allocation = allocation();
    let bytes_ptr = allocation.0.as_mut_ptr();
    let record_ptr = bytes_ptr as *mut ResourceRec;
    unsafe {
        core::ptr::write(record_ptr, ResourceRec::new());
        let name_ptr = bytes_ptr.add(core::mem::size_of::<ResourceRec>())
            as *mut [u8; HPET_RESOURCE_NAME_SIZE];
        initialize_live(&mut *record_ptr, &mut *name_ptr, address, sequence);
        let records = core::slice::from_raw_parts_mut(record_ptr, 1);
        assert!(tree.slots.attach_external_at(records, base));
    }
    record_ptr
}

#[test]
fn name_format_covers_every_sequence_and_preserves_snprintf_bytes() {
    for sequence in 0..=u8::MAX {
        let mut out = [0xa5; HPET_RESOURCE_NAME_SIZE];
        let written = format_name(sequence, &mut out);
        let expected = format!("HPET {sequence}");
        assert_eq!(written, expected.len(), "sequence {sequence}");
        assert_eq!(
            &out[..expected.len()],
            expected.as_bytes(),
            "sequence {sequence}"
        );
        assert_eq!(out[expected.len()], 0, "sequence {sequence}");
        assert!(out[expected.len() + 1..].iter().all(|byte| *byte == 0));
    }
}

#[test]
fn live_record_has_pinned_layout_range_flags_and_identity() {
    assert_eq!(core::mem::size_of::<ResourceRec>(), 64);
    assert_eq!(HPET_RESOURCE_BYTES, 0x49);
    assert_eq!(HPET_RESOURCE_RANGE_SIZE, 1024);

    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"root", IORESOURCE_MEM, 0);
    let rid = EXTERNAL_RID_BASE;
    let record_ptr = attach_hpet(&mut tree, rid, 0xfed0_0000, 7);
    let record = tree.slot(rid).expect("initialized HPET record");
    assert!(core::ptr::eq(record, record_ptr));
    assert_eq!(record.start, 0xfed0_0000);
    assert_eq!(record.end, 0xfed0_03ff);
    assert_eq!(record.flags, IORESOURCE_MEM);
    assert_eq!(tree.name(rid), b"HPET 7");
    assert_eq!(tree.parent(rid), NIL);
    let name_bytes = unsafe {
        core::slice::from_raw_parts(
            (record_ptr as *const u8).add(core::mem::size_of::<ResourceRec>()),
            HPET_RESOURCE_NAME_SIZE,
        )
    };
    assert_eq!(name_bytes, b"HPET 7\0\0\0");

    assert_eq!(insert_resource(&mut tree, root, Some(rid)), 0);
    assert_eq!(tree.parent(rid), root);
    assert_eq!(tree.child(root), rid);
    assert!(core::ptr::eq(tree.slot(rid).unwrap(), record_ptr));
}

#[test]
fn exact_range_insert_rehomes_existing_pnp_record() {
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"root", IORESOURCE_MEM, 0);
    let pnp = tree.new_resource(0xfed0_0000, 0xfed0_03ff, b"PNP0103:00", IORESOURCE_MEM, 0);
    assert_eq!(tree.insert_resource(root, pnp), 0);

    let rid = EXTERNAL_RID_BASE;
    let record_ptr = attach_hpet(&mut tree, rid, 0xfed0_0000, 255);
    assert_eq!(insert_resource(&mut tree, root, Some(rid)), 0);
    assert_eq!(tree.parent(rid), root);
    assert_eq!(tree.child(rid), pnp);
    assert_eq!(tree.parent(pnp), rid);
    assert_eq!(tree.name(rid), b"HPET 255");
    assert_eq!(tree.name(pnp), b"PNP0103:00");
    assert!(core::ptr::eq(tree.slot(rid).unwrap(), record_ptr));
}

#[test]
fn partial_conflict_and_null_resource_preserve_c_results() {
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, 0x2fff, b"root", IORESOURCE_MEM, 0);
    let existing = tree.new_resource(0x1000, 0x18ff, b"existing", IORESOURCE_MEM, 0);
    assert_eq!(tree.insert_resource(root, existing), 0);

    let rid = EXTERNAL_RID_BASE;
    attach_hpet(&mut tree, rid, 0x1800, 0);
    assert_eq!(insert_resource(&mut tree, root, Some(rid)), -16);
    assert_eq!(tree.parent(rid), NIL);
    assert_eq!(tree.parent(existing), root);
    assert_eq!(tree.child(root), existing);
    assert_eq!(insert_resource(&mut tree, root, None), 1);

    // An out-of-root range takes the same -EBUSY conflict leg and leaves the
    // caller-owned record unlinked.
    let mut outside = ResourceTree::NEW;
    let outside_root = outside.new_resource(0, 0x1fff, b"root", IORESOURCE_MEM, 0);
    let outside_rid = EXTERNAL_RID_BASE;
    attach_hpet(&mut outside, outside_rid, 0x1f00, 1);
    assert_eq!(
        insert_resource(&mut outside, outside_root, Some(outside_rid)),
        -16
    );
    assert_eq!(outside.parent(outside_rid), NIL);
}
