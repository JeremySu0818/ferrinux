// SPDX-License-Identifier: GPL-2.0-only
use memblock::alloc::assign_reserved_nodes_from_memory;
use memblock::{
    estimated_nr_free_pages, Region, RegionList, MAX_NUMNODES, MEMBLOCK_ALLOC_ANYWHERE,
    MEMBLOCK_NONE, MEMBLOCK_RSRV_KERN, NUMA_NO_NODE, PAGE_SIZE,
};

fn shape(list: &RegionList) -> Vec<(u64, u64, u32)> {
    list.iter()
        .map(|region| (region.base, region.size, region.flags))
        .collect()
}

#[test]
fn contained_kernel_reservation_does_not_relabel_plain_coverage() {
    let mut reserved = RegionList::new();
    reserved.add(0, 0x2000).unwrap();
    reserved
        .add_with_flags(0x1000, 0x1000, MEMBLOCK_RSRV_KERN)
        .unwrap();

    assert_eq!(shape(&reserved), vec![(0, 0x2000, MEMBLOCK_NONE)]);
    assert_eq!(reserved.reserved_kern_size(MEMBLOCK_ALLOC_ANYWHERE), 0);
}

#[test]
fn overlapping_flags_preserve_existing_regions_and_insert_only_gaps() {
    let mut reserved = RegionList::new();
    reserved.add(0, 0x1000).unwrap();
    reserved.add(0x2000, 0x1000).unwrap();
    reserved
        .add_with_flags(0, 0x3000, MEMBLOCK_RSRV_KERN)
        .unwrap();

    assert_eq!(
        shape(&reserved),
        vec![
            (0, 0x1000, MEMBLOCK_NONE),
            (0x1000, 0x1000, MEMBLOCK_RSRV_KERN),
            (0x2000, 0x1000, MEMBLOCK_NONE),
        ]
    );
    assert_eq!(reserved.total_size(), 0x3000);
    assert_eq!(reserved.reserved_kern_size(MEMBLOCK_ALLOC_ANYWHERE), 0x1000);

    // A later plain reservation cannot take over the kernel gap either.
    reserved.add(0x1000, 0x1000).unwrap();
    assert_eq!(reserved.reserved_kern_size(MEMBLOCK_ALLOC_ANYWHERE), 0x1000);
}

#[test]
fn compatible_regions_merge_but_flag_boundaries_remain() {
    let mut reserved = RegionList::new();
    reserved
        .add_with_flags(0, 0x1000, MEMBLOCK_RSRV_KERN)
        .unwrap();
    reserved
        .add_with_flags(0x1000, 0x1000, MEMBLOCK_RSRV_KERN)
        .unwrap();
    assert_eq!(shape(&reserved), vec![(0, 0x2000, MEMBLOCK_RSRV_KERN)]);

    reserved.add(0x2000, 0x1000).unwrap();
    assert_eq!(
        shape(&reserved),
        vec![
            (0, 0x2000, MEMBLOCK_RSRV_KERN),
            (0x2000, 0x1000, MEMBLOCK_NONE),
        ]
    );
}

#[test]
fn adjacent_reservations_keep_distinct_node_identities() {
    let mut reserved = RegionList::new();
    reserved
        .add_with_node(0, 0x1000, NUMA_NO_NODE, MEMBLOCK_NONE)
        .unwrap();
    reserved
        .add_with_node(0x1000, 0x1000, 0, MEMBLOCK_NONE)
        .unwrap();
    reserved
        .add_with_node(0x2000, 0x1000, MAX_NUMNODES, MEMBLOCK_NONE)
        .unwrap();

    assert_eq!(reserved.cnt(), 3);
    assert_eq!(
        reserved.get(0),
        Some(Region::with_node(0, 0x1000, MEMBLOCK_NONE, NUMA_NO_NODE))
    );
    assert_eq!(
        reserved.get(1),
        Some(Region::with_node(0x1000, 0x1000, MEMBLOCK_NONE, 0))
    );
    assert_eq!(
        reserved.get(2),
        Some(Region::with_node(
            0x2000,
            0x1000,
            MEMBLOCK_NONE,
            MAX_NUMNODES
        ))
    );

    // The neighboring control merges only when node identity also matches.
    let mut compatible = RegionList::new();
    compatible
        .add_with_node(0, 0x1000, NUMA_NO_NODE, MEMBLOCK_NONE)
        .unwrap();
    compatible
        .add_with_node(0x1000, 0x1000, NUMA_NO_NODE, MEMBLOCK_NONE)
        .unwrap();
    assert_eq!(compatible.cnt(), 1);
    assert_eq!(compatible.get(0).unwrap().size, 0x2000);
}

#[test]
fn set_node_splits_boundaries_and_merges_compatible_fragments() {
    let mut reserved = RegionList::new();
    reserved
        .add_with_node(0, 0x5000, NUMA_NO_NODE, MEMBLOCK_RSRV_KERN)
        .unwrap();

    reserved.set_node(0x1000, 0x2000, 0).unwrap();
    assert_eq!(
        reserved.iter().copied().collect::<Vec<_>>(),
        vec![
            Region::with_node(0, 0x1000, MEMBLOCK_RSRV_KERN, NUMA_NO_NODE),
            Region::with_node(0x1000, 0x2000, MEMBLOCK_RSRV_KERN, 0),
            Region::with_node(0x3000, 0x2000, MEMBLOCK_RSRV_KERN, NUMA_NO_NODE),
        ]
    );
    assert_eq!(reserved.total_size(), 0x5000);
    assert_eq!(reserved.reserved_kern_size(MEMBLOCK_ALLOC_ANYWHERE), 0x5000);

    reserved.set_node(0x1000, 0x2000, NUMA_NO_NODE).unwrap();
    assert_eq!(reserved.cnt(), 1);
    assert_eq!(
        reserved.get(0),
        Some(Region::with_node(
            0,
            0x5000,
            MEMBLOCK_RSRV_KERN,
            NUMA_NO_NODE
        ))
    );
    assert_eq!(reserved.total_size(), 0x5000);
}

#[test]
fn reserved_nodes_follow_each_memory_region_and_preserve_outside_ranges() {
    let mut memory = RegionList::new();
    memory
        .add_with_node(0x1000, 0x3000, 0, MEMBLOCK_NONE)
        .unwrap();
    memory
        .add_with_node(0x5000, 0x1000, 1, MEMBLOCK_NONE)
        .unwrap();
    let mut reserved = RegionList::new();
    reserved
        .add_with_node(0, 0x7000, NUMA_NO_NODE, MEMBLOCK_RSRV_KERN)
        .unwrap();

    assign_reserved_nodes_from_memory(&memory, &mut reserved).unwrap();
    assert_eq!(
        reserved.iter().copied().collect::<Vec<_>>(),
        vec![
            Region::with_node(0, 0x1000, MEMBLOCK_RSRV_KERN, NUMA_NO_NODE),
            Region::with_node(0x1000, 0x3000, MEMBLOCK_RSRV_KERN, 0),
            Region::with_node(0x4000, 0x1000, MEMBLOCK_RSRV_KERN, NUMA_NO_NODE),
            Region::with_node(0x5000, 0x1000, MEMBLOCK_RSRV_KERN, 1),
            Region::with_node(0x6000, 0x1000, MEMBLOCK_RSRV_KERN, NUMA_NO_NODE),
        ]
    );
    assert_eq!(reserved.total_size(), 0x7000);
    assert_eq!(reserved.reserved_kern_size(MEMBLOCK_ALLOC_ANYWHERE), 0x7000);
}

#[test]
fn removal_preserves_flags_on_both_split_fragments() {
    let mut reserved = RegionList::new();
    reserved
        .add_with_flags(0, 0x3000, MEMBLOCK_RSRV_KERN)
        .unwrap();
    reserved.remove(0x1000, 0x1000).unwrap();

    assert_eq!(
        shape(&reserved),
        vec![
            (0, 0x1000, MEMBLOCK_RSRV_KERN),
            (0x2000, 0x1000, MEMBLOCK_RSRV_KERN),
        ]
    );
    assert_eq!(reserved.reserved_kern_size(MEMBLOCK_ALLOC_ANYWHERE), 0x2000);
}

#[test]
fn estimate_uses_kernel_reservations_and_page_granularity() {
    let mut memory = RegionList::new();
    memory.add(0, 8 * PAGE_SIZE).unwrap();
    let mut reserved = RegionList::new();
    reserved.add(PAGE_SIZE, PAGE_SIZE).unwrap();
    reserved
        .add_with_flags(2 * PAGE_SIZE, 2 * PAGE_SIZE, MEMBLOCK_RSRV_KERN)
        .unwrap();

    assert_eq!(
        reserved.reserved_kern_size(MEMBLOCK_ALLOC_ANYWHERE),
        2 * PAGE_SIZE
    );
    assert_eq!(reserved.reserved_kern_size(3 * PAGE_SIZE), PAGE_SIZE);
    // 8 total pages - 2 kernel-reserved pages = 6 estimated free pages.
    assert_eq!(estimated_nr_free_pages(&memory, &reserved), 6);
}

#[test]
fn trim_then_remove_uses_current_region_size_for_accounting() {
    let mut memory = RegionList::new();
    memory.add(0x1000, 0x1c00).unwrap();
    memory.add(0x10000, 0x1000).unwrap();
    assert_eq!(memory.total_size(), 0x2c00);

    memory.trim_memory(PAGE_SIZE);
    assert_eq!(memory.get(0).unwrap().size, 0x1000);
    assert_eq!(memory.total_size(), 0x2c00);

    // memblock_remove_region subtracts the region's current (trimmed) size,
    // not the pre-trim size.  The remaining discrepancy is intentional.
    memory.remove(0x1000, 0x1000).unwrap();
    assert_eq!(memory.total_size(), 0x1c00);
    assert_eq!(memory.cnt(), 1);
    assert_eq!(memory.get(0).unwrap().base, 0x10000);
    assert_eq!(memory.get(0).unwrap().size, 0x1000);
}

#[test]
fn randomized_sequences_match_independent_byte_coverage_model() {
    let mut reserved = RegionList::new();
    let mut coverage = [None::<u32>; 64];
    let mut random = 0x4d59_5df4_d0f3_3173u64;

    for _ in 0..1000 {
        random = random
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let base = (random as usize) % 64;
        random = random
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let len = 1 + (random as usize) % 8;
        let end = (base + len).min(64);
        random = random
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let remove = random & 1 != 0;
        let flags = if random & 2 == 0 {
            MEMBLOCK_NONE
        } else {
            MEMBLOCK_RSRV_KERN
        };

        if remove {
            reserved.remove(base as u64, (end - base) as u64).unwrap();
            coverage[base..end].fill(None);
        } else {
            reserved
                .add_with_flags(base as u64, (end - base) as u64, flags)
                .unwrap();
            for byte in &mut coverage[base..end] {
                if byte.is_none() {
                    *byte = Some(flags);
                }
            }
        }

        let mut expected = Vec::new();
        let mut at = 0usize;
        while at < coverage.len() {
            let Some(flags) = coverage[at] else {
                at += 1;
                continue;
            };
            let start = at;
            at += 1;
            while at < coverage.len() && coverage[at] == Some(flags) {
                at += 1;
            }
            expected.push((start as u64, (at - start) as u64, flags));
        }
        assert_eq!(shape(&reserved), expected, "randomized step");
        let region_sum = reserved
            .iter()
            .fold(0u64, |sum, region| sum.wrapping_add(region.size));
        assert_eq!(reserved.total_size(), region_sum, "randomized total_size");
    }
}

#[test]
fn region_constructor_keeps_default_flags_compatible() {
    assert_eq!(Region::new(4, 8).flags, MEMBLOCK_NONE);
    assert_eq!(
        Region::with_flags(4, 8, MEMBLOCK_RSRV_KERN),
        Region {
            base: 4,
            size: 8,
            flags: MEMBLOCK_RSRV_KERN,
            nid: 0,
        }
    );
}
