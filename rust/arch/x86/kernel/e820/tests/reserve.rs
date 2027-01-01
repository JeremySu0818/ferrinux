// SPDX-License-Identifier: GPL-2.0-only

use e820::{
    late_soft_root_needed, ram_alignment, ram_buffer_range, reserve_resources,
    reserve_resources_late, reserve_resources_late_report, reserve_resources_report, E820Entry,
    ReserveError, E820_MAX_ENTRIES, E820_TYPE_ACPI, E820_TYPE_RAM, E820_TYPE_RESERVED,
    E820_TYPE_SOFT_RESERVED,
};
use resource::{
    ResourceRec, ResourceTree, EXTERNAL_RID_BASE, IORESOURCE_BUSY, IORESOURCE_MEM,
    IORESOURCE_SYSTEM_RAM, IORES_DESC_ACPI_TABLES, IORES_DESC_RESERVED, IORES_DESC_SOFT_RESERVED,
    NIL,
};

fn entry(addr: u64, size: u64, kind: u32) -> E820Entry {
    E820Entry {
        addr,
        size,
        r#type: kind,
    }
}

fn records(len: usize) -> &'static mut [ResourceRec] {
    Box::leak(vec![ResourceRec::new(); len].into_boxed_slice())
}

fn run(table: &[E820Entry]) -> (ResourceTree, *mut ResourceRec) {
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"iomem", IORESOURCE_MEM, 0);
    tree.iomem_root = root;
    let records = records(table.len());
    let ptr = records.as_mut_ptr();
    reserve_resources(table, &mut tree, records, root).unwrap();
    (tree, ptr)
}

fn children(tree: &ResourceTree, root: resource::Rid) -> Vec<resource::Rid> {
    let mut result = Vec::new();
    let mut current = tree.child(root);
    while current != NIL {
        result.push(current);
        current = tree.sibling(current);
    }
    result
}

#[test]
fn early_producer_fills_live_records_and_defers_only_device_regions() {
    let table = [
        entry(0x1000, 0x1000, E820_TYPE_RAM),
        entry(0x3000, 0x1000, E820_TYPE_ACPI),
        entry(0x8000, 0x1000, E820_TYPE_RESERVED),
        entry(0x100000, 0x2000, E820_TYPE_RESERVED),
        entry(0x200000, 0x1000, E820_TYPE_SOFT_RESERVED),
    ];
    let (tree, raw) = run(&table);
    let root = tree.iomem_root;
    let first = EXTERNAL_RID_BASE;
    let acpi = first + 1;
    let low_reserved = first + 2;
    let deferred = first + 3;
    let soft = first + 4;

    assert_eq!(children(&tree, root), vec![first, acpi, low_reserved]);
    assert_eq!(tree.parent(first), root);
    assert_eq!(tree.parent(acpi), root);
    assert_eq!(tree.parent(low_reserved), root);
    assert_eq!(tree.parent(deferred), NIL);
    assert_eq!(tree.parent(soft), NIL);
    assert_eq!(tree.name(first), b"System RAM");
    assert_eq!(tree.name(acpi), b"ACPI Tables");
    assert_eq!(
        tree.slot(first).unwrap().flags,
        IORESOURCE_SYSTEM_RAM | IORESOURCE_BUSY
    );
    assert_eq!(
        tree.slot(acpi).unwrap().flags,
        IORESOURCE_MEM | IORESOURCE_BUSY
    );
    assert_eq!(tree.slot(acpi).unwrap().desc, IORES_DESC_ACPI_TABLES);
    assert_eq!(tree.slot(low_reserved).unwrap().desc, IORES_DESC_RESERVED);
    assert_eq!(tree.slot(deferred).unwrap().flags, IORESOURCE_MEM);
    assert_eq!(tree.slot(soft).unwrap().desc, IORES_DESC_SOFT_RESERVED);
    assert_eq!(unsafe { &*raw }.parent as resource::Rid, root);
    assert_eq!(unsafe { &*raw.add(3) }.parent as resource::Rid, NIL);
}

#[test]
fn insertion_rehomes_the_array_records_and_preserves_conflicts() {
    let table = [
        entry(0x1800, 0x800, E820_TYPE_RAM),
        entry(0x1000, 0x2000, E820_TYPE_RAM),
        entry(0x1800, 0x4000, E820_TYPE_RAM),
    ];
    let (tree, raw) = run(&table);
    let root = tree.iomem_root;
    let first = EXTERNAL_RID_BASE;
    let container = first + 1;
    let conflict = first + 2;

    // The second entry absorbs the first; the third partially overlaps the
    // container and is rejected without being linked or retried.
    assert_eq!(tree.parent(first), container);
    assert_eq!(tree.parent(container), root);
    assert_eq!(tree.child(container), first);
    assert_eq!(tree.parent(conflict), NIL);
    assert_eq!(
        tree.slot(conflict).unwrap().flags,
        IORESOURCE_SYSTEM_RAM | IORESOURCE_BUSY
    );
    assert_eq!(unsafe { &*raw }.parent as resource::Rid, container);
    assert_eq!(unsafe { &*raw.add(2) }.parent as resource::Rid, NIL);
}

#[test]
fn zero_sized_and_wrapped_entries_keep_c_unsigned_semantics() {
    let (zero_tree, _) = run(&[entry(0, 0, E820_TYPE_RAM)]);
    let zero = EXTERNAL_RID_BASE;
    assert_eq!(zero_tree.slot(zero).unwrap().start, 0);
    assert_eq!(zero_tree.slot(zero).unwrap().end, u64::MAX);
    assert_eq!(zero_tree.resource_size(zero), 0);
    assert_eq!(zero_tree.parent(zero), zero_tree.iomem_root);

    let (wrapped_tree, _) = run(&[entry(u64::MAX, 2, E820_TYPE_RAM)]);
    let wrapped = EXTERNAL_RID_BASE;
    assert_eq!(wrapped_tree.slot(wrapped).unwrap().start, u64::MAX);
    assert_eq!(wrapped_tree.slot(wrapped).unwrap().end, 0);
    assert_eq!(wrapped_tree.parent(wrapped), NIL);
}

#[test]
fn empty_length_mismatch_and_duplicate_attachment_are_explicit() {
    let (empty_tree, _) = run(&[]);
    assert_eq!(empty_tree.used_count(), 1); // only the inline root
    assert!(empty_tree.slot(EXTERNAL_RID_BASE).is_none());

    let table = [entry(0x1000, 0x1000, E820_TYPE_RAM)];
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"iomem", IORESOURCE_MEM, 0);
    tree.iomem_root = root;
    assert_eq!(
        reserve_resources(&table, &mut tree, records(0), root),
        Err(ReserveError::LengthMismatch)
    );

    let first = records(1);
    let first_ptr = first.as_mut_ptr();
    assert_eq!(reserve_resources(&table, &mut tree, first, root), Ok(()));
    let before = unsafe { &*first_ptr }.start;
    let second = records(1);
    second[0].start = 0xdead;
    let second_ptr = second.as_mut_ptr();
    assert_eq!(
        reserve_resources(&table, &mut tree, second, root),
        Err(ReserveError::AlreadyAttached)
    );
    assert_eq!(unsafe { &*second_ptr }.start, 0xdead);
    assert_eq!(unsafe { &*first_ptr }.start, before);
}

#[test]
fn late_walk_inserts_deferred_records_into_their_live_roots() {
    let table = [
        entry(0x100000, 0x1000, E820_TYPE_RAM),
        entry(0x200000, 0x1000, E820_TYPE_RESERVED),
        entry(0x300000, 0x1000, E820_TYPE_SOFT_RESERVED),
        entry(u64::MAX, 2, E820_TYPE_RESERVED),
    ];
    let (mut tree, raw) = run(&table);
    let iomem_root = tree.iomem_root;
    let soft_root = tree.new_resource(
        0,
        u64::MAX,
        b"Soft Reserved",
        IORESOURCE_MEM,
        IORES_DESC_SOFT_RESERVED,
    );
    assert_eq!(
        reserve_resources_late(&table, &mut tree, iomem_root, soft_root),
        Ok(())
    );
    let reserved = EXTERNAL_RID_BASE + 1;
    let soft = EXTERNAL_RID_BASE + 2;
    let zero_end = EXTERNAL_RID_BASE + 3;
    assert_eq!(tree.parent(reserved), iomem_root);
    assert_eq!(tree.parent(soft), soft_root);
    assert_eq!(tree.parent(zero_end), NIL);
    assert_eq!(unsafe { &*raw.add(1) }.parent as resource::Rid, iomem_root);
    assert_eq!(unsafe { &*raw.add(2) }.parent as resource::Rid, soft_root);
}

#[test]
fn late_missing_soft_root_is_rejected_before_any_insertion() {
    let table = [
        entry(0x200000, 0x1000, E820_TYPE_RESERVED),
        entry(0x300000, 0x1000, E820_TYPE_SOFT_RESERVED),
    ];
    let (mut tree, _) = run(&table);
    let iomem_root = tree.iomem_root;
    let reserved = EXTERNAL_RID_BASE;
    let soft = EXTERNAL_RID_BASE + 1;
    assert_eq!(late_soft_root_needed(&table, &tree), Ok(true));
    assert_eq!(
        reserve_resources_late(&table, &mut tree, iomem_root, NIL),
        Err(ReserveError::MissingSoftRoot)
    );
    assert_eq!(tree.parent(reserved), NIL);
    assert_eq!(tree.parent(soft), NIL);
}

#[test]
fn ram_buffer_ranges_use_the_pinned_alignment_and_wrap_rules() {
    assert_eq!(ram_alignment(0), 64 * 1024);
    assert_eq!(ram_alignment(1024 * 1024), 1024 * 1024);
    assert_eq!(ram_alignment(16 * 1024 * 1024), 64 * 1024 * 1024);
    assert_eq!(
        ram_buffer_range(&entry(0x100000, 0x1000, E820_TYPE_RAM)),
        Some((0x101000, 0x1fffff))
    );
    assert_eq!(
        ram_buffer_range(&entry(0, 0x1000, E820_TYPE_RAM)),
        Some((0x1000, 0xffff))
    );
    assert_eq!(
        ram_buffer_range(&entry(0, 0x1000, E820_TYPE_RESERVED)),
        None
    );
    assert_eq!(ram_buffer_range(&entry(u64::MAX, 0, E820_TYPE_RAM)), None);
}

#[test]
fn report_distinguishes_success_conflict_and_deferred_insertion() {
    let table = [
        entry(0x1000, 0x1000, E820_TYPE_RAM),
        entry(0x1800, 0x1000, E820_TYPE_RAM),
        entry(0x200000, 0x1000, E820_TYPE_RESERVED),
    ];
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"iomem", IORESOURCE_MEM, 0);
    tree.iomem_root = root;
    let early = reserve_resources_report(&table, &mut tree, records(3), root).unwrap();
    assert!(early.early_linked(0));
    assert!(!early.early_linked(1));
    assert!(!early.early_linked(2));

    let late = reserve_resources_late_report(&table, &mut tree, root, NIL).unwrap();
    assert!(late.late_linked(1));
    assert!(late.late_linked(2));
    assert_ne!(tree.parent(EXTERNAL_RID_BASE + 1), NIL);
    assert_ne!(tree.parent(EXTERNAL_RID_BASE + 2), NIL);
}

#[test]
fn report_rejects_oversized_table_before_attachment() {
    let table = vec![entry(0x1000, 0x1000, E820_TYPE_RAM); E820_MAX_ENTRIES + 1];
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"iomem", IORESOURCE_MEM, 0);
    tree.iomem_root = root;
    assert_eq!(
        reserve_resources_report(&table, &mut tree, records(table.len()), root),
        Err(ReserveError::Capacity)
    );
    assert_eq!(
        reserve_resources_late_report(&table, &mut tree, root, NIL),
        Err(ReserveError::Capacity)
    );
    assert_eq!(
        late_soft_root_needed(&table, &tree),
        Err(ReserveError::Capacity)
    );

    let valid = [entry(0x1000, 0x1000, E820_TYPE_RAM)];
    assert!(reserve_resources_report(&valid, &mut tree, records(1), root).is_ok());
    assert!(reserve_resources_late_report(&valid, &mut tree, root, NIL).is_ok());
}

#[test]
fn late_walk_requires_matching_early_attachment() {
    let table = [
        entry(0x200000, 0x1000, E820_TYPE_RESERVED),
        entry(0x300000, 0x1000, E820_TYPE_SOFT_RESERVED),
    ];
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"iomem", IORESOURCE_MEM, 0);
    tree.iomem_root = root;
    assert_eq!(
        late_soft_root_needed(&table, &tree),
        Err(ReserveError::NotAttached)
    );
    assert_eq!(
        reserve_resources_late(&table, &mut tree, root, NIL),
        Err(ReserveError::NotAttached)
    );
    assert_eq!(
        reserve_resources_late_report(&table, &mut tree, root, NIL),
        Err(ReserveError::NotAttached)
    );
    // An empty late walk has no record access and remains a valid no-op.
    assert!(reserve_resources_late(&[], &mut tree, root, NIL).is_ok());

    assert!(reserve_resources(&table[..1], &mut tree, records(1), root).is_ok());
    assert_eq!(
        late_soft_root_needed(&table, &tree),
        Err(ReserveError::NotAttached)
    );
    assert_eq!(late_soft_root_needed(&table[..1], &tree), Ok(false));
    assert_eq!(late_soft_root_needed(&[], &tree), Ok(false));
    let before = tree.used_count();
    assert_eq!(
        reserve_resources_late(&table, &mut tree, root, NIL),
        Err(ReserveError::NotAttached)
    );
    assert_eq!(tree.used_count(), before);
}
