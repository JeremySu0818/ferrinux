//! ioapic_setup_resources / ioapic_insert_resources
//! host cells (arch/x86/kernel/apic/io_apic.c:2500-2602).

use apic::ioapic_resources::*;
use resource::{
    ResourceRec, ResourceTree, EXTERNAL_RID_BASE, IORESOURCE_BUSY, IORESOURCE_MEM, IORES_DESC_NONE,
    NIL,
};

#[test]
fn setup_names_and_flags() {
    assert!(ioapic_setup_resources(0).is_none());
    let res = ioapic_setup_resources(2).expect("res");
    assert_eq!(&res[0].as_ref().unwrap().name[..8], b"IOAPIC 0");
    assert_eq!(&res[1].as_ref().unwrap().name[..8], b"IOAPIC 1");
    assert_eq!(
        res[0].as_ref().unwrap().flags,
        IORESOURCE_MEM | resource::IORESOURCE_BUSY
    );
    assert!(res[2].is_none());
    let mut short = [0u8; 4];
    assert_eq!(
        format_name(0, &mut short),
        Err(IoapicResourceError::Capacity)
    );
    let mut valid = [0u8; IOAPIC_RESOURCE_NAME_SIZE];
    assert_eq!(format_name(0, &mut valid), Ok(9));
    assert_eq!(&valid[..9], b"IOAPIC 0\0");
    assert_eq!(
        format_name(usize::MAX, &mut valid),
        Err(IoapicResourceError::Capacity)
    );
}

#[test]
fn windows_and_insert() {
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"PCI mem", IORESOURCE_MEM, IORES_DESC_NONE);
    tree.iomem_root = root;
    let mut res = ioapic_setup_resources(2).expect("res");
    ioapic_fill_windows(&mut res, &[0xFEC00000, 0xFEC01000]);
    assert_eq!(res[0].as_ref().unwrap().start, 0xFEC00000);
    assert_eq!(res[0].as_ref().unwrap().end, 0xFEC003FF);
    assert_eq!(ioapic_insert_resources(&mut tree, root, &res), 0);
    assert_ne!(tree.child(root), resource::NIL);
    let first = tree.child(root);
    assert_eq!(tree.slot(first).unwrap().start, 0xFEC00000);
    assert_eq!(tree.name_len(first), 8);
}

#[test]
fn live_array_names_ranges_and_insertion_use_caller_storage() {
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"PCI mem", IORESOURCE_MEM, IORES_DESC_NONE);
    tree.iomem_root = root;
    let records = Box::leak(vec![ResourceRec::new(); 2].into_boxed_slice());
    let records_ptr = records.as_mut_ptr();
    let names = Box::leak(vec![0u8; 2 * IOAPIC_RESOURCE_NAME_SIZE].into_boxed_slice());
    let addresses = [0xFEC00000, 0xFEC01000];
    assert_eq!(
        setup_resources_live(&mut tree, records, names, EXTERNAL_RID_BASE, &addresses,),
        Ok(())
    );
    let first = EXTERNAL_RID_BASE;
    let second = first + 1;
    assert_eq!(tree.name(first), b"IOAPIC 0");
    let mut expected_name = [0u8; IOAPIC_RESOURCE_NAME_SIZE];
    let expected_len = format_name(0, &mut expected_name).unwrap();
    assert_eq!(tree.name(first), &expected_name[..expected_len - 1]);
    assert_eq!(tree.name(second), b"IOAPIC 1");
    assert_eq!(tree.slot(first).unwrap().start, 0xFEC00000);
    assert_eq!(tree.slot(first).unwrap().end, 0xFEC003FF);
    assert_eq!(
        tree.slot(first).unwrap().flags,
        IORESOURCE_MEM | IORESOURCE_BUSY
    );
    assert_eq!(insert_resources_live(&mut tree, root, first, 2), 0);
    assert_eq!(tree.parent(first), root);
    assert_eq!(tree.parent(second), root);
    assert_eq!(unsafe { &*records_ptr }.parent as resource::Rid, root);
}

#[test]
fn live_insert_conflict_is_counted_without_freeing_the_record() {
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"PCI mem", IORESOURCE_MEM, IORES_DESC_NONE);
    let occupied = tree.new_resource(0x1000, 0x1900, b"occupied", IORESOURCE_MEM, IORES_DESC_NONE);
    assert_eq!(tree.insert_resource(root, occupied), 0);
    let records = Box::leak(vec![ResourceRec::new()].into_boxed_slice());
    let names = Box::leak(vec![0u8; IOAPIC_RESOURCE_NAME_SIZE].into_boxed_slice());
    assert_eq!(
        setup_resources_live(&mut tree, records, names, EXTERNAL_RID_BASE, &[0x1800],),
        Ok(())
    );
    let rid = EXTERNAL_RID_BASE;
    let report = insert_resources_live_with_report(&mut tree, root, rid, 1).unwrap();
    assert_eq!(report.failed, 1);
    assert!(!report.linked[0]);
    assert_eq!(tree.parent(rid), NIL);
    assert!(tree.slot(rid).is_some());
    assert_eq!(
        insert_resources_live_with_report(&mut tree, root, rid, MAX_IOAPICS_RES + 1),
        Err(IoapicResourceError::Capacity)
    );
}

#[test]
fn live_setup_length_mismatch_does_not_attach() {
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"PCI mem", IORESOURCE_MEM, IORES_DESC_NONE);
    tree.iomem_root = root;
    let records = Box::leak(vec![ResourceRec::new()].into_boxed_slice());
    let names = Box::leak(vec![0u8; 2 * IOAPIC_RESOURCE_NAME_SIZE].into_boxed_slice());
    assert_eq!(
        setup_resources_live(
            &mut tree,
            records,
            names,
            EXTERNAL_RID_BASE,
            &[0x1000, 0x2000],
        ),
        Err(IoapicResourceError::LengthMismatch)
    );
    let records = Box::leak(vec![ResourceRec::new(); 2].into_boxed_slice());
    let names = Box::leak(vec![0u8; 2 * IOAPIC_RESOURCE_NAME_SIZE].into_boxed_slice());
    assert_eq!(
        setup_resources_live(
            &mut tree,
            records,
            names,
            EXTERNAL_RID_BASE,
            &[0x1000, 0x2000],
        ),
        Ok(())
    );
    assert_eq!(tree.parent(EXTERNAL_RID_BASE), NIL);
    assert_eq!(tree.parent(EXTERNAL_RID_BASE + 1), NIL);
    assert_eq!(root, tree.iomem_root);
}

#[test]
fn live_setup_rejects_excess_ioapics_without_attaching() {
    let mut tree = ResourceTree::NEW;
    let records = Box::leak(vec![ResourceRec::new(); MAX_IOAPICS_RES + 1].into_boxed_slice());
    let names =
        Box::leak(vec![0u8; (MAX_IOAPICS_RES + 1) * IOAPIC_RESOURCE_NAME_SIZE].into_boxed_slice());
    let addresses = [0x1000; MAX_IOAPICS_RES + 1];
    assert_eq!(
        setup_resources_live(&mut tree, records, names, EXTERNAL_RID_BASE, &addresses,),
        Err(IoapicResourceError::Capacity)
    );

    // A failed oversized request must not consume an external RID region.
    let records = Box::leak(vec![ResourceRec::new()].into_boxed_slice());
    let names = Box::leak(vec![0u8; IOAPIC_RESOURCE_NAME_SIZE].into_boxed_slice());
    assert_eq!(
        setup_resources_live(&mut tree, records, names, EXTERNAL_RID_BASE, &[0x1000]),
        Ok(())
    );
}

#[test]
fn external_base_validates_the_complete_rid_range() {
    assert_eq!(external_base(0, 1), Ok(EXTERNAL_RID_BASE));
    assert_eq!(external_base(2, 2), Ok(EXTERNAL_RID_BASE + 2));
    assert_eq!(
        external_base(usize::MAX, 1),
        Err(IoapicResourceError::Capacity)
    );
    assert_eq!(
        external_base(u32::MAX as usize, 1),
        Err(IoapicResourceError::Capacity)
    );
    assert_eq!(
        external_base(0, MAX_IOAPICS_RES + 1),
        Err(IoapicResourceError::Capacity)
    );
    assert_eq!(
        external_base(u32::MAX as usize, 2),
        Err(IoapicResourceError::Capacity)
    );
}

#[test]
#[should_panic(expected = "IOAPIC resource capacity")]
fn legacy_setup_rejects_excess_ioapics() {
    let _ = ioapic_setup_resources(MAX_IOAPICS_RES + 1);
}

#[test]
fn empty_setup_and_insert_are_noops() {
    let mut tree = ResourceTree::NEW;
    let records = Box::leak(Vec::new().into_boxed_slice());
    let names = Box::leak(Vec::new().into_boxed_slice());
    assert_eq!(
        setup_resources_live(&mut tree, records, names, resource::Rid::MAX, &[]),
        Ok(())
    );
    assert!(!tree.has_external_region(resource::Rid::MAX, 0));
    assert_eq!(
        insert_resources_live_with_report(&mut tree, resource::Rid::MAX, resource::Rid::MAX, 0),
        Ok(IoapicInsertReport::default())
    );
    assert_eq!(tree.used_count(), 0);
}

#[test]
fn live_setup_rejects_rid_overflow_without_attaching() {
    let mut tree = ResourceTree::NEW;
    let records = Box::leak(vec![ResourceRec::new()].into_boxed_slice());
    let names = Box::leak(vec![0u8; IOAPIC_RESOURCE_NAME_SIZE].into_boxed_slice());
    assert_eq!(
        setup_resources_live(&mut tree, records, names, resource::Rid::MAX, &[0x1000]),
        Err(IoapicResourceError::Capacity)
    );

    let records = Box::leak(vec![ResourceRec::new()].into_boxed_slice());
    let names = Box::leak(vec![0u8; IOAPIC_RESOURCE_NAME_SIZE].into_boxed_slice());
    assert_eq!(
        setup_resources_live(&mut tree, records, names, EXTERNAL_RID_BASE, &[0x1000]),
        Ok(())
    );
}
