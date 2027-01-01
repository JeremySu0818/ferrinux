// SPDX-License-Identifier: GPL-2.0-only

use resource::standard_io::{
    external_base, reserve_standard_io_resources, STANDARD_IO_COUNT, STANDARD_IO_RESOURCES,
};
use resource::{
    ResourceRec, ResourceTree, Rid, EXTERNAL_RID_BASE, IORESOURCE_BUSY, IORESOURCE_IO,
    IORESOURCE_IO_16BIT_ADDR, IORESOURCE_WINDOW, IORES_DESC_NONE, NIL,
};

fn records(len: usize) -> &'static mut [ResourceRec] {
    Box::leak(vec![ResourceRec::new(); len].into_boxed_slice())
}

fn io_root(tree: &mut ResourceTree) -> Rid {
    tree.new_resource(0, 0xffff, b"PCI IO", IORESOURCE_IO, IORES_DESC_NONE)
}

fn child_ranges(tree: &ResourceTree, parent: Rid) -> Vec<(u64, u64)> {
    let mut result = Vec::new();
    let mut rid = tree.child(parent);
    while rid != NIL {
        let rec = tree.slot(rid).expect("linked resource");
        result.push((rec.start, rec.end));
        rid = tree.sibling(rid);
    }
    result
}

#[test]
fn standard_records_are_exact_and_rehome_under_pci_window() {
    let mut tree = ResourceTree::NEW;
    let root = io_root(&mut tree);
    let vga = tree.new_resource(0x3c0, 0x3df, b"vga+", IORESOURCE_IO, IORES_DESC_NONE);
    assert_eq!(tree.request_resource(root, vga), 0);
    let base = external_base(0, 0).unwrap();
    let results = reserve_standard_io_resources(&mut tree, records(STANDARD_IO_COUNT), root, base)
        .expect("standard producer");
    assert_eq!(results, [0; STANDARD_IO_COUNT]);
    assert!(tree.has_external_region(base, STANDARD_IO_COUNT));

    for (index, spec) in STANDARD_IO_RESOURCES.iter().enumerate() {
        let rid = base + index as Rid;
        let rec = tree.slot(rid).expect("standard record");
        assert_eq!((rec.start, rec.end), (spec.start, spec.end));
        assert_eq!(rec.flags, IORESOURCE_BUSY | IORESOURCE_IO);
        assert_eq!(tree.name(rid), spec.name.to_bytes());
        assert_eq!(tree.parent(rid), root);
    }

    let window = tree.new_resource(
        0,
        0xcf7,
        b"PCI Bus 0000:00",
        IORESOURCE_IO | IORESOURCE_IO_16BIT_ADDR | IORESOURCE_WINDOW,
        IORES_DESC_NONE,
    );
    assert_eq!(tree.insert_resource(root, window), 0);
    for index in 0..STANDARD_IO_COUNT {
        assert_eq!(tree.parent(base + index as Rid), window);
    }
    let mut expected: Vec<(u64, u64)> = STANDARD_IO_RESOURCES
        .iter()
        .map(|spec| (spec.start, spec.end))
        .collect();
    expected.push((0x3c0, 0x3df));
    assert_eq!(child_ranges(&tree, window), expected);
    assert!(expected.len() > 8, "the census must not truncate at eight");
}

#[test]
fn later_rtc_and_serial_claims_preserve_sorted_standard_children() {
    let mut tree = ResourceTree::NEW;
    let root = io_root(&mut tree);
    let vga = tree.new_resource(0x3c0, 0x3df, b"vga+", IORESOURCE_IO, IORES_DESC_NONE);
    assert_eq!(tree.request_resource(root, vga), 0);
    let base = external_base(0, 0).unwrap();
    let results = reserve_standard_io_resources(&mut tree, records(STANDARD_IO_COUNT), root, base)
        .expect("standard producer");
    assert_eq!(results, [0; STANDARD_IO_COUNT]);

    let window = tree.new_resource(
        0,
        0xcf7,
        b"PCI Bus 0000:00",
        IORESOURCE_IO | IORESOURCE_IO_16BIT_ADDR | IORESOURCE_WINDOW,
        IORES_DESC_NONE,
    );
    assert_eq!(tree.insert_resource(root, window), 0);
    let rtc = tree.new_resource(
        0x70,
        0x77,
        b"PNP0B00:00",
        IORESOURCE_IO | IORESOURCE_IO_16BIT_ADDR,
        IORES_DESC_NONE,
    );
    assert_eq!(tree.insert_resource(window, rtc), 0);
    let serial = tree.new_resource(
        0x3f8,
        0x3ff,
        b"serial",
        IORESOURCE_IO | IORESOURCE_BUSY,
        IORES_DESC_NONE,
    );
    assert_eq!(tree.insert_resource(window, serial), 0);

    let rtc_at = STANDARD_IO_RESOURCES
        .iter()
        .position(|spec| spec.start > 0x70)
        .unwrap();
    let mut expected: Vec<(u64, u64)> = STANDARD_IO_RESOURCES
        .iter()
        .map(|spec| (spec.start, spec.end))
        .collect();
    expected.insert(rtc_at, (0x70, 0x77));
    expected.push((0x3c0, 0x3df));
    expected.push((0x3f8, 0x3ff));
    assert_eq!(child_ranges(&tree, window), expected);
    assert_eq!(tree.parent(rtc), window);
    assert_eq!(tree.parent(serial), window);
}

#[test]
fn request_conflict_is_reported_without_linking_or_rolling_back_others() {
    let mut tree = ResourceTree::NEW;
    let root = io_root(&mut tree);
    let conflict = tree.new_resource(
        0x20,
        0x21,
        b"existing-pic1",
        IORESOURCE_IO | IORESOURCE_BUSY,
        IORES_DESC_NONE,
    );
    assert_eq!(tree.insert_resource(root, conflict), 0);
    let base = external_base(0, 0).unwrap();
    let results = reserve_standard_io_resources(&mut tree, records(STANDARD_IO_COUNT), root, base)
        .expect("conflicts are reported, not hidden");
    assert_eq!(results[1], -16);
    assert_eq!(tree.parent(base + 1), NIL);
    for (index, result) in results.iter().enumerate() {
        if index != 1 {
            assert_eq!(*result, 0, "request {index}");
            assert_eq!(tree.parent(base + index as Rid), root);
        }
    }
}

#[test]
fn attachment_and_length_failures_do_not_publish_records() {
    let mut tree = ResourceTree::NEW;
    let root = io_root(&mut tree);
    let short = records(STANDARD_IO_COUNT - 1);
    assert_eq!(
        reserve_standard_io_resources(&mut tree, short, root, EXTERNAL_RID_BASE),
        Err(resource::standard_io::StandardIoError::LengthMismatch)
    );
    assert_eq!(tree.used_count(), 1);

    let first = records(STANDARD_IO_COUNT);
    assert!(tree.slots.attach_external(first));
    let second = records(STANDARD_IO_COUNT);
    assert_eq!(
        reserve_standard_io_resources(&mut tree, second, root, EXTERNAL_RID_BASE),
        Err(resource::standard_io::StandardIoError::AttachmentFailed)
    );
    assert!(tree.has_external_region(EXTERNAL_RID_BASE, STANDARD_IO_COUNT));
}

#[test]
fn external_base_accounts_for_both_existing_arrays() {
    assert_eq!(external_base(2, 3).unwrap(), EXTERNAL_RID_BASE + 5);
    assert!(external_base(usize::MAX, 0).is_err());
}
