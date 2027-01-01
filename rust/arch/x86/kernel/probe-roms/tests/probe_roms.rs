// SPDX-License-Identifier: GPL-2.0-only

use probe_roms::{probe_roms, ProbeRomsError};
use resource::{ResourceTree, IORESOURCE_BUSY, IORESOURCE_MEM, IORESOURCE_READONLY, NIL};

const FLAGS: u64 = IORESOURCE_BUSY | IORESOURCE_READONLY | IORESOURCE_MEM;

fn tree() -> (ResourceTree, resource::Rid) {
    let mut tree = ResourceTree::NEW;
    let root = tree.new_resource(0, u64::MAX, b"iomem", IORESOURCE_MEM, 0);
    tree.iomem_root = root;
    (tree, root)
}

fn make_rom(memory: &mut [u8], address: usize, length: usize) {
    assert!(length >= 3 && address + length <= memory.len());
    memory[address] = 0x55;
    memory[address + 1] = 0xaa;
    memory[address + 2] = (length / 512) as u8;
    let sum = memory[address..address + length - 1]
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    memory[address + length - 1] = (!sum).wrapping_add(1);
}

fn children(tree: &ResourceTree, root: resource::Rid) -> Vec<(u64, u64, Vec<u8>)> {
    let mut result = Vec::new();
    let mut rid = tree.child(root);
    while rid != NIL {
        let rec = tree.slot(rid).unwrap();
        result.push((rec.start, rec.end, tree.name(rid).to_vec()));
        rid = tree.sibling(rid);
    }
    result
}

#[test]
fn valid_video_and_adapter_roms_are_requested_in_range_order() {
    let mut memory = vec![0u8; 0x100000];
    make_rom(&mut memory, 0xc0000, 512);
    make_rom(&mut memory, 0xc8000, 512);
    make_rom(&mut memory, 0xc9000, 1024);
    let (mut tree, root) = tree();
    probe_roms(&mut tree, root, |address| memory.get(address).copied()).unwrap();
    assert_eq!(
        children(&tree, root),
        vec![
            (0xc0000, 0xc01ff, b"Video ROM".to_vec()),
            (0xc8000, 0xc81ff, b"Adapter ROM".to_vec()),
            (0xc9000, 0xc93ff, b"Adapter ROM".to_vec()),
            (0xf0000, 0xfffff, b"System ROM".to_vec()),
        ]
    );
    assert_eq!(tree.events(), 0);
    for rid in [tree.child(root), tree.sibling(tree.child(root))] {
        assert_ne!(rid, NIL);
        assert_eq!(tree.slot(rid).unwrap().flags, FLAGS);
    }
}

#[test]
fn extension_rom_uses_its_declared_size_and_checksum() {
    let mut memory = vec![0u8; 0x100000];
    make_rom(&mut memory, 0xe0000, 0x10000);
    let (mut tree, root) = tree();
    probe_roms(&mut tree, root, |address| memory.get(address).copied()).unwrap();
    assert_eq!(
        children(&tree, root),
        vec![
            (0xe0000, 0xeffff, b"Extension ROM".to_vec()),
            (0xf0000, 0xfffff, b"System ROM".to_vec()),
        ]
    );
}

#[test]
fn nofault_reads_skip_rom_but_keep_system_rom() {
    let mut memory = vec![0u8; 0x100000];
    make_rom(&mut memory, 0xc0000, 512);
    let (mut tree, root) = tree();
    probe_roms(&mut tree, root, |address| {
        if (0xc0000..0xc0200).contains(&address) {
            None
        } else {
            memory.get(address).copied()
        }
    })
    .unwrap();
    assert_eq!(
        children(&tree, root),
        vec![(0xf0000, 0xfffff, b"System ROM".to_vec())]
    );
}

#[test]
fn request_conflict_is_reported_without_linking_video() {
    let mut memory = vec![0u8; 0x100000];
    make_rom(&mut memory, 0xc0000, 512);
    let (mut tree, root) = tree();
    let occupied = tree.new_resource(
        0xc0000,
        0xc7fff,
        b"occupied",
        IORESOURCE_MEM | IORESOURCE_BUSY,
        0,
    );
    assert_eq!(tree.insert_resource(root, occupied), 0);
    let ids = probe_roms(&mut tree, root, |address| memory.get(address).copied()).unwrap();
    assert!(!ids.requested[8]);
    assert_eq!(tree.parent(ids.video), NIL);
    assert!(ids.requested[0]);
}

#[test]
fn allocation_failure_rolls_back_earlier_inline_resources() {
    let (mut tree, root) = tree();
    let mut fillers = Vec::new();
    loop {
        let rid = tree.new_resource(0x100000, 0x100000, b"fill", IORESOURCE_MEM, 0);
        if rid == NIL {
            break;
        }
        fillers.push(rid);
    }
    // Leave exactly three slots: three ROM allocations succeed and the fourth
    // fails. The rollback must restore both the count and the root child list.
    for _ in 0..3 {
        tree.free_resource(fillers.pop().expect("filler RID"));
    }
    let before = tree.used_count();
    assert_eq!(
        probe_roms(&mut tree, root, |_| Some(0)),
        Err(ProbeRomsError::Capacity)
    );
    assert_eq!(tree.used_count(), before);
    assert_eq!(tree.child(root), NIL);
}
