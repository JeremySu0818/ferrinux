// SPDX-License-Identifier: GPL-2.0-only
//! SlabMmStruct pins: sorted backed VMA insertion, find/intersection,
//! overlap and range failures, exhaustion, and unmap recycling.

use buddy::{
    zone_spans, BuddyObjModel, MemmapSpan, PageArena, SectionTable, MIGRATE_UNMOVABLE,
    NR_SECTION_ROOTS, ZONE_DMA,
};
use memblock::RegionList;
use mmap::slab_mm::{deserialize, serialize, SlabMmStruct};
use mmap::{
    do_brk, do_madvise, do_mlock, do_mmap, do_mprotect, do_mremap, do_munlock, do_munmap,
    get_unmapped_area, mmap_region, remap_file_pages, MmStruct, VmArea, VmaStore, MADV_RANDOM,
    MADV_REMOVE, MADV_SEQUENTIAL, MAP_ANONYMOUS, MAP_FIXED, MAP_PRIVATE, MAX_VMAS, MREMAP_FIXED,
    MREMAP_MAYMOVE, PROT_READ, PROT_WRITE, VM_LOCKED, VM_READ,
};
use slub::cache::KmemCache;
use slub::geometry::{KmemCacheOrderObjects, OO_SHIFT};
use slub::gfp;
use slub::slab::{object_address, SlabError, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};

const ZONE_BASE: u64 = 0x3000_0000_0000;

/// Keep sparse allocations independent so writes to a page do not split
/// the race and borrow tracking ranges for the root table. The model borrows
/// the entire fixture until its last use, including the indirect allocations.
#[derive(Default)]
struct Fixture {
    roots: Vec<u64>,
    maps: Vec<MemmapSpan>,
    sparse: Vec<Vec<u8>>,
    pages: Vec<u8>,
}

impl Fixture {
    fn seeded_model(&mut self) -> BuddyObjModel<'_> {
        let mut memory = RegionList::new();
        memory.add(0, 256 << 20).unwrap();
        let spans = zone_spans(&memory, 0x10000);
        self.roots = vec![0; NR_SECTION_ROOTS];
        self.maps = vec![MemmapSpan::ZERO; 64];
        self.pages = vec![0; 8 << 20];
        self.sparse.clear();
        let mut table = SectionTable::new(&mut self.roots, &mut self.maps);
        let mut alloc = |size: u64, align: u64, _min: u64| {
            // Moving the Vec handles never moves their buffers. No buffer is
            // resized after publication. Padding covers every aligned extent.
            assert!(align.is_power_of_two());
            let len = usize::try_from(size.checked_add(align - 1).unwrap()).unwrap();
            self.sparse.push(vec![0; len]);
            let base = self.sparse.last_mut().unwrap().as_mut_ptr() as u64;
            base.next_multiple_of(align)
        };
        table.memblocks_present(&memory, &mut alloc).unwrap();
        table.sparse_init(&memory, &mut alloc).unwrap();
        let pages = buddy::PageData::new(0, &mut self.pages);
        let mut model = BuddyObjModel::new(ZONE_BASE, PageArena::new(table), pages, &spans, false);
        model.memmap_init(&memory, 0x10000).unwrap();
        model
            .memmap_init_reserved_pages(&RegionList::new(), 0x10000)
            .unwrap();
        model
    }
}

fn vma_cache() -> KmemCache {
    let mut c = KmemCache::new_zero();
    c.name = "vma";
    c.object_size = 64;
    c.size = 64;
    c.offset = 32;
    c.allocflags = gfp::GFP_COMP;
    c.oo = KmemCacheOrderObjects { x: 64 };
    c.min = c.oo;
    c
}

fn new_mm<'w, 'a>(model: &'w mut BuddyObjModel<'a>) -> SlabMmStruct<'w, 'a> {
    SlabMmStruct::new(
        model,
        &[ZONE_DMA],
        0,
        &vma_cache(),
        0,
        gfp::GFP_ALLOWED_MASK_BOOT,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .expect("mm")
}

fn new_mm_with_order<'w, 'a>(
    model: &'w mut BuddyObjModel<'a>,
    pfn: u64,
    order: usize,
    objects: u32,
) -> SlabMmStruct<'w, 'a> {
    model
        .oracle_seed_buddy_block(ZONE_DMA, order, MIGRATE_UNMOVABLE as usize, pfn)
        .unwrap();
    let mut cache = vma_cache();
    cache.oo = KmemCacheOrderObjects {
        x: ((order as u32) << OO_SHIFT) + objects,
    };
    cache.min = cache.oo;
    SlabMmStruct::new(
        model,
        &[ZONE_DMA],
        0,
        &cache,
        0,
        gfp::GFP_ALLOWED_MASK_BOOT,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .expect("mm")
}

fn new_mm_with_capacity<'w, 'a>(
    model: &'w mut BuddyObjModel<'a>,
    pfn: u64,
    objects: u32,
) -> SlabMmStruct<'w, 'a> {
    new_mm_with_order(model, pfn, 0, objects)
}

fn full_capacity_range(i: usize) -> (u64, u64) {
    match i {
        0 => (0x1000, 0x3000),
        1 => (0x3000, 0x5000),
        _ => {
            let start = 0x5000 + (i as u64 - 2) * 0x1000;
            (start, start + 0x1000)
        }
    }
}

fn insert_full_capacity_records(mm: &mut SlabMmStruct<'_, '_>) {
    for i in 0..MAX_VMAS {
        let (start, end) = full_capacity_range(i);
        mm.insert(vma(start, end)).unwrap();
    }
}

fn vma(start: u64, end: u64) -> VmArea {
    VmArea {
        vm_start: start,
        vm_end: end,
        vm_flags: VM_READ,
        vm_pgoff: 0,
        vm_file: 0,
        allocated: true,
        unfaulted_anon: false,
    }
}

#[test]
fn record_roundtrip() {
    let mut v = vma(0x1000, 0x5000);
    v.vm_pgoff = 0x42;
    v.vm_file = 9;
    assert_eq!(deserialize(&serialize(&v)), v);
    let old = serialize(&v);
    assert_eq!(&old[41..], &[0; 23]);
    v.vm_file = 0;
    v.unfaulted_anon = true;
    let bytes = serialize(&v);
    assert_eq!(bytes[41], 1);
    assert_eq!(&bytes[42..], &[0; 22]);
    assert_eq!(deserialize(&bytes), v);
    #[cfg(target_pointer_width = "64")]
    assert_eq!(core::mem::size_of::<VmArea>(), 48);
}

#[test]
fn insert_sorted_find_and_unmap_recycle() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 700)
                .unwrap();
            let mut mm = new_mm(&mut model);

            // Out-of-order insertion lands sorted by vm_start.
            assert_eq!(mm.insert(vma(0x8000, 0x9000)).unwrap(), 0);
            assert_eq!(mm.insert(vma(0x2000, 0x3000)).unwrap(), 0);
            assert_eq!(mm.insert(vma(0x5000, 0x6000)).unwrap(), 1);
            assert_eq!(mm.map_count(), 3);
            assert_eq!(mm.get(0).unwrap().vm_start, 0x2000);
            assert_eq!(mm.get(1).unwrap().vm_start, 0x5000);
            assert_eq!(mm.get(2).unwrap().vm_start, 0x8000);

            // find_vma: first with vm_end > addr.
            assert_eq!(mm.find_vma(0x2500).unwrap().vm_start, 0x2000);
            assert_eq!(mm.find_vma(0x9000), None);
            assert_eq!(mm.find_vma_intersection(0x5500, 0x5600), Some(1));
            assert_eq!(mm.find_vma_intersection(0x3000, 0x4000), None);

            // Failures leave state unchanged.
            assert_eq!(mm.insert(vma(0x2800, 0x2900)), Err(-17), "overlap");
            assert_eq!(mm.insert(vma(0xA000, 0xA000)), Err(-22), "empty range");
            assert_eq!(mm.map_count(), 3);

            // Unmap frees the object; the slot and object recycle.
            assert!(mm.unmap(1));
            assert_eq!(mm.map_count(), 2);
            assert_eq!(mm.get(1).unwrap().vm_start, 0x8000);
            assert_eq!(mm.insert(vma(0x5000, 0x6000)).unwrap(), 1);
            assert_eq!(mm.map_count(), 3);
            assert!(!mm.unmap(99));

            // The two-step parts release (the parts carry the model
            // borrow — B4a: the buddy return runs inside free_mm).
            let parts = mm.into_parts();
            let parts = parts.free_mm().unwrap();
            assert!(parts.slots.iter().all(|slot| slot.is_none()));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn insert_exhaustion_is_enomem() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 701)
                .unwrap();
            let mut mm = new_mm(&mut model);
            for i in 0..MAX_VMAS as u64 {
                let start = 0x1000 + i * 0x1000;
                mm.insert(vma(start, start + 0x1000)).unwrap();
            }
            assert_eq!(mm.map_count(), MAX_VMAS);
            assert_eq!(
                mm.insert(vma(
                    0x1000 * (MAX_VMAS as u64 + 1),
                    0x1000 * (MAX_VMAS as u64 + 2)
                )),
                Err(-12),
                "-ENOMEM"
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn release_map_change_failure_preserves_slots_and_clean_release_clears_them() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            fn run(corrupt: bool) {
                let mut fixture = Fixture::default();
                let mut model = fixture.seeded_model();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 9, buddy::MIGRATE_MOVABLE as usize, 0)
                    .unwrap();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 9, MIGRATE_UNMOVABLE as usize, 512)
                    .unwrap();
                if corrupt {
                    model.zones[ZONE_DMA].free_area[buddy::free::MAX_PAGE_ORDER as usize]
                        .free_list[MIGRATE_UNMOVABLE as usize]
                        .next = buddy::LIST_POISON1;
                }
                let mut cache = vma_cache();
                cache.object_size = 4096;
                cache.size = 4096;
                cache.oo = KmemCacheOrderObjects::oo_make(9, 4096);
                cache.min = cache.oo;
                let mut mm = SlabMmStruct::new(
                    &mut model,
                    &[ZONE_DMA],
                    0,
                    &cache,
                    0,
                    gfp::GFP_ALLOWED_MASK_BOOT,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .expect("order-9 VMA store");
                let h0 = mm.insert(vma(0x8000, 0x9000)).unwrap();
                let h1 = mm.insert(vma(0x2000, 0x3000)).unwrap();
                let mut parts = mm.into_parts();
                let slots = parts.slots;
                let result = parts.free_mm_mut();

                if corrupt {
                    assert!(matches!(
                        result,
                        Err(SlabError::Buddy(buddy::BuddyObjError::CorruptList { .. }))
                    ));
                    assert_eq!(parts.slots, slots);
                    assert!(parts.slots[h0].is_some());
                    assert!(parts.slots[h1].is_some());
                } else {
                    result.unwrap();
                    assert!(parts.slots.iter().all(|slot| slot.is_none()));
                }
            }

            run(false);
            run(true);
        })
        .unwrap()
        .join()
        .unwrap();
}

fn snapshot<S: VmaStore>(mm: &S) -> Vec<VmArea> {
    let mut out = Vec::new();
    mm.for_each_vma(&mut |v| out.push(*v));
    out
}

fn assert_identity_case(
    records: &[(u64, u64)],
    capacity: u32,
    pfn: u64,
    start: u64,
    len: u64,
    expected: Result<(), i32>,
    expected_slots: &[u32],
) {
    let mut fixture = Fixture::default();
    let mut model = fixture.seeded_model();
    let mut mm = new_mm_with_capacity(&mut model, pfn, capacity);
    for &(start, end) in records {
        mm.insert(vma(start, end)).unwrap();
    }
    assert_eq!(do_munmap(&mut mm, start, len), expected);
    let parts = mm.into_parts();
    for (i, expected) in expected_slots.iter().enumerate() {
        assert_eq!(parts.slots[i], Some(object_address(pfn, 64, *expected)));
    }
    assert!(parts.slots[expected_slots.len()..]
        .iter()
        .all(|slot| slot.is_none()));
    let parts = parts.free_mm().unwrap();
    assert!(parts.slots.iter().all(|slot| slot.is_none()));
}

/// Differential: the same do_mmap/do_munmap/mmap_region sequence
/// on MmStruct and SlabMmStruct must yield identical snapshots,
/// errno results and locked_vm accounting.
#[test]
fn differential_do_mmap_against_mmstruct() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 702)
                .unwrap();
            let mut plain = MmStruct::default();
            let mut backed = new_mm(&mut model);

            // Anonymous mmap (top-down search).
            let a1 = do_mmap(
                &mut plain,
                0,
                0,
                0x4000,
                PROT_READ,
                MAP_PRIVATE | MAP_ANONYMOUS,
                0,
                0xffff,
                false,
            )
            .unwrap();
            let a2 = do_mmap(
                &mut backed,
                0,
                0,
                0x4000,
                PROT_READ,
                MAP_PRIVATE | MAP_ANONYMOUS,
                0,
                0xffff,
                false,
            )
            .unwrap();
            assert_eq!(a1, a2);
            assert_eq!(snapshot(&plain), snapshot(&backed));

            // Fixed mmap with mergeable adjacency.
            let base = 0x1000_0000;
            assert_eq!(
                do_mmap(
                    &mut plain,
                    0,
                    base,
                    0x1000,
                    PROT_READ,
                    MAP_PRIVATE | MAP_FIXED | MAP_ANONYMOUS,
                    0,
                    0xffff,
                    false
                )
                .unwrap(),
                base
            );
            assert_eq!(
                do_mmap(
                    &mut backed,
                    0,
                    base,
                    0x1000,
                    PROT_READ,
                    MAP_PRIVATE | MAP_FIXED | MAP_ANONYMOUS,
                    0,
                    0xffff,
                    false
                )
                .unwrap(),
                base
            );
            assert_eq!(snapshot(&plain), snapshot(&backed), "adjacent merge");

            // mmap_region direct insertion.
            mmap_region(&mut plain, base + 0x2000, base + 0x3000, VM_READ, 1, 0).unwrap();
            mmap_region(&mut backed, base + 0x2000, base + 0x3000, VM_READ, 1, 0).unwrap();
            assert_eq!(snapshot(&plain), snapshot(&backed));

            // Overlap: both -ENOMEM, state unchanged.
            assert_eq!(
                mmap_region(&mut plain, base, base + 0x1000, VM_READ, 0, 0),
                Err(-12)
            );
            assert_eq!(
                mmap_region(&mut backed, base, base + 0x1000, VM_READ, 0, 0),
                Err(-12)
            );
            assert_eq!(snapshot(&plain), snapshot(&backed));

            // Split via do_munmap (interior cut).
            assert_eq!(do_munmap(&mut plain, a1 + 0x1000, 0x1000), Ok(()));
            assert_eq!(do_munmap(&mut backed, a2 + 0x1000, 0x1000), Ok(()));
            assert_eq!(snapshot(&plain), snapshot(&backed), "split");

            // Unaligned munmap: both -EINVAL.
            assert_eq!(do_munmap(&mut plain, a1 + 1, 0x1000), Err(-22));
            assert_eq!(do_munmap(&mut backed, a2 + 1, 0x1000), Err(-22));

            // get_unmapped_area agrees.
            assert_eq!(
                get_unmapped_area(&plain, 0, 0x2000),
                get_unmapped_area(&backed, 0, 0x2000)
            );
            assert_eq!(plain.locked_vm, backed.locked_vm);
            assert_eq!(plain.map_count, backed.map_count());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn differential_mprotect_madvise_mlock() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 704)
                .unwrap();
            let mut plain = MmStruct::default();
            let mut backed = new_mm(&mut model);
            let base = 0x3000_0000;
            mmap_region(
                &mut plain,
                base,
                base + 0x4000,
                VM_READ | mmap::VM_MAYREAD | mmap::VM_MAYWRITE | mmap::VM_MAYEXEC,
                0,
                0,
            )
            .unwrap();
            mmap_region(
                &mut backed,
                base,
                base + 0x4000,
                VM_READ | mmap::VM_MAYREAD | mmap::VM_MAYWRITE | mmap::VM_MAYEXEC,
                0,
                0,
            )
            .unwrap();
            assert_eq!(snapshot(&plain), snapshot(&backed));

            // mprotect a middle page: splits on both stores.
            assert_eq!(
                do_mprotect(&mut plain, base + 0x1000, 0x1000, PROT_WRITE, false),
                Ok(())
            );
            assert_eq!(
                do_mprotect(&mut backed, base + 0x1000, 0x1000, PROT_WRITE, false),
                Ok(())
            );
            assert_eq!(snapshot(&plain), snapshot(&backed), "mprotect split");

            // madvise flag behavior.
            assert_eq!(
                do_madvise(&mut plain, base, 0x4000, MADV_SEQUENTIAL),
                Ok(())
            );
            assert_eq!(
                do_madvise(&mut backed, base, 0x4000, MADV_SEQUENTIAL),
                Ok(())
            );
            assert_eq!(snapshot(&plain), snapshot(&backed), "madvise");
            assert_eq!(do_madvise(&mut plain, base, 0x4000, MADV_RANDOM), Ok(()));
            assert_eq!(do_madvise(&mut backed, base, 0x4000, MADV_RANDOM), Ok(()));
            assert_eq!(snapshot(&plain), snapshot(&backed));

            // mlock / munlock accounting.
            assert_eq!(
                do_mlock(&mut plain, base, 0x2000, true, 1024, false, true),
                Ok(())
            );
            assert_eq!(
                do_mlock(&mut backed, base, 0x2000, true, 1024, false, true),
                Ok(())
            );
            assert_eq!((plain.locked_vm, backed.locked_vm), (2, 2));
            assert_eq!(snapshot(&plain), snapshot(&backed), "mlock");
            assert_eq!(
                do_munlock(&mut plain, base, 0x1000, 1024, false, true),
                Ok(())
            );
            assert_eq!(
                do_munlock(&mut backed, base, 0x1000, 1024, false, true),
                Ok(())
            );
            assert_eq!((plain.locked_vm, backed.locked_vm), (1, 1));
            assert_eq!(snapshot(&plain), snapshot(&backed), "munlock");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn differential_mremap_brk_madvise_remove() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 705)
                .unwrap();
            let mut plain = MmStruct::default();
            let mut backed = new_mm(&mut model);
            let base = 0x4000_0000;
            mmap_region(
                &mut plain,
                base,
                base + 0x4000,
                VM_READ | mmap::VM_MAYREAD | mmap::VM_MAYWRITE | mmap::VM_MAYEXEC,
                3,
                0,
            )
            .unwrap();
            mmap_region(
                &mut backed,
                base,
                base + 0x4000,
                VM_READ | mmap::VM_MAYREAD | mmap::VM_MAYWRITE | mmap::VM_MAYEXEC,
                3,
                0,
            )
            .unwrap();
            // Shrink in place.
            assert_eq!(
                do_mremap(&mut plain, base, 0x4000, 0x2000, 0, 0).unwrap(),
                base
            );
            assert_eq!(
                do_mremap(&mut backed, base, 0x4000, 0x2000, 0, 0).unwrap(),
                base
            );
            assert_eq!(snapshot(&plain), snapshot(&backed), "mremap shrink");
            // Move with MAYMOVE.
            let t1 = do_mremap(&mut plain, base, 0x2000, 0x2000, MREMAP_MAYMOVE, 0).unwrap();
            let t2 = do_mremap(&mut backed, base, 0x2000, 0x2000, MREMAP_MAYMOVE, 0).unwrap();
            assert_eq!(t1, t2);
            assert_eq!(snapshot(&plain), snapshot(&backed), "mremap move");

            let before = snapshot(&plain);
            assert_eq!(do_madvise(&mut plain, t1, 0x1000, MADV_REMOVE), Err(-22));
            assert_eq!(do_madvise(&mut backed, t2, 0x1000, MADV_REMOVE), Err(-22));
            assert_eq!(snapshot(&plain), before);
            assert_eq!(snapshot(&backed), before);

            // do_brk: grow from start_brk, then shrink.
            plain.start_brk = 0x5000_0000;
            backed.start_brk = 0x5000_0000;
            assert_eq!(do_brk(&mut plain, 0x5000_2000, 0xffff), 0x5000_2000);
            assert_eq!(do_brk(&mut backed, 0x5000_2000, 0xffff), 0x5000_2000);
            assert_eq!(snapshot(&plain), snapshot(&backed), "brk grow");
            assert_eq!(do_brk(&mut plain, 0x5000_1000, 0xffff), 0x5000_1000);
            assert_eq!(do_brk(&mut backed, 0x5000_1000, 0xffff), 0x5000_1000);
            assert_eq!(snapshot(&plain), snapshot(&backed), "brk shrink");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn differential_remap_file_pages() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 706)
                .unwrap();
            let mut plain = MmStruct::default();
            let mut backed = new_mm(&mut model);
            let base = 0x6000_0000;
            let flags =
                VM_READ | mmap::VM_SHARED | mmap::VM_MAYREAD | mmap::VM_MAYWRITE | mmap::VM_MAYEXEC;
            mmap_region(&mut plain, base, base + 0x2000, flags, 0, 7).unwrap();
            mmap_region(&mut backed, base, base + 0x2000, flags, 0, 7).unwrap();
            // prot must be 0 on both.
            assert_eq!(
                remap_file_pages(&mut plain, base, 0x1000, PROT_READ, 0x10, 0, 0xffff),
                Err(-22)
            );
            assert_eq!(
                remap_file_pages(&mut backed, base, 0x1000, PROT_READ, 0x10, 0, 0xffff),
                Err(-22)
            );
            assert_eq!(
                remap_file_pages(&mut plain, base, 0x1000, 0, 0x10, 0, 0xffff),
                Ok(())
            );
            assert_eq!(
                remap_file_pages(&mut backed, base, 0x1000, 0, 0x10, 0, 0xffff),
                Ok(())
            );
            assert_eq!(snapshot(&plain), snapshot(&backed), "remap_file_pages");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn differential_locked_vm_accounting() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 703)
                .unwrap();
            let mut plain = MmStruct::default();
            let mut backed = new_mm(&mut model);
            let base = 0x2000_0000;
            mmap_region(
                &mut plain,
                base,
                base + 0x3000,
                VM_READ | mmap::VM_LOCKED,
                0,
                0,
            )
            .unwrap();
            mmap_region(
                &mut backed,
                base,
                base + 0x3000,
                VM_READ | mmap::VM_LOCKED,
                0,
                0,
            )
            .unwrap();
            assert_eq!((plain.locked_vm, backed.locked_vm), (3, 3));
            do_munmap(&mut plain, base + 0x1000, 0x1000).unwrap();
            do_munmap(&mut backed, base + 0x1000, 0x1000).unwrap();
            assert_eq!((plain.locked_vm, backed.locked_vm), (2, 2));
            assert_eq!(snapshot(&plain), snapshot(&backed));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn split_preserves_order_pgoff_and_recycling() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 711)
                .unwrap();
            let mut mm = new_mm(&mut model);
            mm.insert(vma(0x1000, 0x5000)).unwrap();
            let mut middle = vma(0x5000, 0x9000);
            middle.vm_pgoff = 7;
            middle.vm_flags |= mmap::VM_WRITE;
            mm.insert(middle).unwrap();
            mm.insert(vma(0x9000, 0xb000)).unwrap();

            assert_eq!(mm.split_vma(1, 0x7000), Ok(2));
            let expected = vec![
                vma(0x1000, 0x5000),
                VmArea {
                    vm_pgoff: 7,
                    vm_flags: middle.vm_flags,
                    ..vma(0x5000, 0x7000)
                },
                VmArea {
                    vm_pgoff: 9,
                    vm_flags: middle.vm_flags,
                    ..vma(0x7000, 0x9000)
                },
                vma(0x9000, 0xb000),
            ];
            assert_eq!(snapshot(&mm), expected);
            assert_eq!(mm.map_count(), 4);

            assert!(mm.unmap(2));
            assert_eq!(mm.insert(vma(0x7000, 0x9000)), Ok(2));
            assert_eq!(mm.map_count(), 4);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn split_right_allocation_failure_preserves_left() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 710)
                .unwrap();
            let mut cache = vma_cache();
            cache.oo = KmemCacheOrderObjects { x: 1 };
            cache.min = cache.oo;
            let mut mm = SlabMmStruct::new(
                &mut model,
                &[ZONE_DMA],
                0,
                &cache,
                0,
                gfp::GFP_ALLOWED_MASK_BOOT,
                SLAB_ALLOC_DEFAULT,
                NUMA_NO_NODE,
            )
            .unwrap();
            mm.insert(vma(0x1000, 0x5000)).unwrap();
            let before = snapshot(&mm);
            assert_eq!(mm.split_vma(0, 0x3000), Err(-12));
            assert_eq!(snapshot(&mm), before);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn replace_all_allocation_failure_preserves_original() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            for (pfn, objects, replacement_count) in [(713, 1, 2), (714, 2, 3)] {
                let mut fixture = Fixture::default();
                let mut model = fixture.seeded_model();
                model
                    .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, pfn)
                    .unwrap();
                let mut cache = vma_cache();
                cache.oo = KmemCacheOrderObjects { x: objects };
                cache.min = cache.oo;
                let mut mm = SlabMmStruct::new(
                    &mut model,
                    &[ZONE_DMA],
                    0,
                    &cache,
                    0,
                    gfp::GFP_ALLOWED_MASK_BOOT,
                    SLAB_ALLOC_DEFAULT,
                    NUMA_NO_NODE,
                )
                .unwrap();
                let original = vma(0x1000, 0x5000);
                mm.insert(original).unwrap();
                let before = snapshot(&mm);

                // An interior unmap needs left and right remainders.  The
                // second case also has one fresh allocation before the
                // exhausting allocation, exercising reverse-order undo.
                let left = VmArea {
                    vm_end: 0x3000,
                    ..original
                };
                let right = VmArea {
                    vm_start: 0x3000,
                    vm_pgoff: 2,
                    ..original
                };
                let third = VmArea {
                    vm_start: 0x5000,
                    vm_end: 0x7000,
                    vm_pgoff: 4,
                    ..original
                };
                let replacements = [left, right, third];
                assert_eq!(mm.replace_all(&replacements[..replacement_count]), Err(-12));
                assert_eq!(snapshot(&mm), before);
                assert_eq!(mm.map_count(), 1);

                // The failed transaction must not consume or corrupt the
                // original object's recycling path.
                assert!(mm.unmap(0));
                assert_eq!(mm.insert(original), Ok(0));
                let extra = vma(0x9000, 0xb000);
                if objects == 2 {
                    assert_eq!(mm.insert(extra), Ok(1));
                } else {
                    assert_eq!(mm.insert(extra), Err(-12));
                }
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn do_munmap_allocation_failure_preserves_original() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 715)
                .unwrap();
            let mut cache = vma_cache();
            cache.oo = KmemCacheOrderObjects { x: 1 };
            cache.min = cache.oo;
            let mut mm = SlabMmStruct::new(
                &mut model,
                &[ZONE_DMA],
                0,
                &cache,
                0,
                gfp::GFP_ALLOWED_MASK_BOOT,
                SLAB_ALLOC_DEFAULT,
                NUMA_NO_NODE,
            )
            .unwrap();
            let original = vma(0x1000, 0x5000);
            mm.insert(original).unwrap();
            let before = snapshot(&mm);

            // The interior unmap needs left and right remainders, but the
            // one-object pool cannot allocate the right remainder.
            assert_eq!(do_munmap(&mut mm, 0x3000, 0x1000), Err(-12));
            assert_eq!(snapshot(&mm), before);
            assert_eq!(mm.map_count(), 1);
            assert!(mm.unmap(0));
            assert_eq!(mm.insert(original), Ok(0));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn do_munmap_directional_capacity_matrix() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            struct Case {
                name: &'static str,
                records: &'static [(u64, u64)],
                capacity: u32,
                start: u64,
                len: u64,
                expected: Result<(), i32>,
                ranges: &'static [(u64, u64, u64)],
            }
            let cases = [
                Case {
                    name: "A/1",
                    records: &[(0x1000, 0x5000)],
                    capacity: 1,
                    start: 0x3000,
                    len: 0x1000,
                    expected: Err(-12),
                    ranges: &[(0x1000, 0x5000, 0)],
                },
                Case {
                    name: "A/2",
                    records: &[(0x1000, 0x5000)],
                    capacity: 2,
                    start: 0x3000,
                    len: 0x1000,
                    expected: Err(-12),
                    ranges: &[(0x1000, 0x3000, 0), (0x3000, 0x5000, 2)],
                },
                Case {
                    name: "A/3",
                    records: &[(0x1000, 0x5000)],
                    capacity: 3,
                    start: 0x3000,
                    len: 0x1000,
                    expected: Ok(()),
                    ranges: &[(0x1000, 0x3000, 0), (0x4000, 0x5000, 3)],
                },
                Case {
                    name: "AB/2",
                    records: &[(0x1000, 0x5000), (0x5000, 0x9000)],
                    capacity: 2,
                    start: 0x3000,
                    len: 0x4000,
                    expected: Err(-12),
                    ranges: &[(0x1000, 0x5000, 0), (0x5000, 0x9000, 0)],
                },
                Case {
                    name: "AB/3",
                    records: &[(0x1000, 0x5000), (0x5000, 0x9000)],
                    capacity: 3,
                    start: 0x3000,
                    len: 0x4000,
                    expected: Err(-12),
                    ranges: &[
                        (0x1000, 0x3000, 0),
                        (0x3000, 0x5000, 2),
                        (0x5000, 0x9000, 0),
                    ],
                },
                Case {
                    name: "AB/4",
                    records: &[(0x1000, 0x5000), (0x5000, 0x9000)],
                    capacity: 4,
                    start: 0x3000,
                    len: 0x4000,
                    expected: Ok(()),
                    ranges: &[(0x1000, 0x3000, 0), (0x7000, 0x9000, 2)],
                },
            ];
            let mut failures = Vec::new();
            for (index, case) in cases.iter().enumerate() {
                let mut fixture = Fixture::default();
                let mut model = fixture.seeded_model();
                let mut mm = new_mm_with_capacity(&mut model, 720 + index as u64, case.capacity);
                for &(start, end) in case.records {
                    mm.insert(vma(start, end)).unwrap();
                }
                let result = do_munmap(&mut mm, case.start, case.len);
                let ranges: Vec<(u64, u64, u64)> = snapshot(&mm)
                    .iter()
                    .map(|v| (v.vm_start, v.vm_end, v.vm_pgoff))
                    .collect();
                // Machine-readable observation for tools/oracle/vma.
                let pages: u64 = ranges
                    .iter()
                    .map(|(lo, hi, _)| (hi - lo) / mmap::PAGE_SIZE)
                    .sum();
                print!(
                    "{} ret={} count={} total={} locked={}",
                    case.name,
                    result.err().unwrap_or(0),
                    mm.map_count(),
                    pages,
                    mm.locked_vm
                );
                for &(lo, hi, offset) in &ranges {
                    print!(" {lo},{hi},{offset}");
                }
                println!();
                if result != case.expected || ranges.as_slice() != case.ranges {
                    failures.push(case.name);
                }
            }
            assert!(
                failures.is_empty(),
                "directional cases failed: {:?}",
                failures
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn mremap_copy_then_source_split_matrix() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            for (fail, capacity) in [(0, 4), (1, 2), (2, 3)] {
                let mut fixture = Fixture::default();
                let mut model = fixture.seeded_model();
                let mut mm = new_mm_with_capacity(&mut model, 740 + fail, capacity);
                mm.insert(vma(0x1000, 0x5000)).unwrap();
                let result = do_mremap(
                    &mut mm,
                    0x3000,
                    0x1000,
                    0x1000,
                    MREMAP_MAYMOVE | mmap::MREMAP_FIXED,
                    0x9000,
                );
                let records = snapshot(&mm);
                let pages: u64 = records
                    .iter()
                    .map(|v| (v.vm_end - v.vm_start) / mmap::PAGE_SIZE)
                    .sum();
                println!("move fail={fail} result={result:?}");
                print!("cleanup fail={fail} count={} total={pages}", mm.map_count());
                for v in &records {
                    print!(" {},{},{}", v.vm_start, v.vm_end, v.vm_pgoff);
                }
                println!();
                assert_eq!(mm.find_vma(0x9000).unwrap().vm_pgoff, 2);
                if fail == 0 {
                    assert_eq!(result, Ok(0x9000));
                    assert!(mm.find_vma_intersection(0x3000, 0x4000).is_none());
                } else {
                    // move_vma returns the destination after a successful
                    // copy even when best-effort source cleanup fails.
                    assert_eq!(result, Ok(0x9000));
                    assert!(mm.find_vma_intersection(0x3000, 0x4000).is_some());
                }
                do_munmap(&mut mm, 0x1000, 0x9000).unwrap();
                assert_eq!(mm.map_count(), 0);
                for i in 0..u64::from(capacity) {
                    mm.insert(vma((i + 1) << 12, (i + 2) << 12)).unwrap();
                }
                assert_eq!(mm.insert(vma(0x9000, 0xa000)), Err(-12));
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn mremap_move_cleanup_failure_returns_destination_and_preserves_accounting() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            for (fail, capacity) in [(0, 4), (1, 2), (2, 3)] {
                let mut fixture = Fixture::default();
                let mut model = fixture.seeded_model();
                let mut mm = new_mm_with_capacity(&mut model, 750 + fail, capacity);
                let mut source = vma(0x1000, 0x5000);
                source.vm_flags |= VM_LOCKED;
                mm.insert(source).unwrap();
                mm.locked_vm = 4;
                let result = do_mremap(
                    &mut mm,
                    0x3000,
                    0x1000,
                    0x1000,
                    MREMAP_MAYMOVE | MREMAP_FIXED,
                    0x9000,
                );
                let records = snapshot(&mm);
                let pages: u64 = records
                    .iter()
                    .map(|v| (v.vm_end - v.vm_start) / mmap::PAGE_SIZE)
                    .sum();
                println!("move_locked fail={fail} result={result:?}");
                print!(
                    "move_locked_cleanup fail={fail} count={} total={pages} locked={}",
                    mm.map_count(),
                    mm.locked_vm
                );
                for v in &records {
                    print!(" {},{},{}", v.vm_start, v.vm_end, v.vm_pgoff);
                }
                println!();
                assert_eq!(result, Ok(0x9000));
                assert_eq!(mm.find_vma(0x9000).unwrap().vm_pgoff, 2);
                assert_eq!(pages, if fail == 0 { 4 } else { 5 });
                assert_eq!(mm.locked_vm, pages);
                if fail == 0 {
                    assert!(mm.find_vma_intersection(0x3000, 0x4000).is_none());
                } else {
                    assert!(mm.find_vma_intersection(0x3000, 0x4000).is_some());
                }
                do_munmap(&mut mm, 0x1000, 0x9000).unwrap();
                assert_eq!(mm.map_count(), 0);
                assert_eq!(mm.locked_vm, 0);
                for i in 0..u64::from(capacity) {
                    mm.insert(vma((i + 1) << 12, (i + 2) << 12)).unwrap();
                }
                assert_eq!(mm.insert(vma(0x9000, 0xa000)), Err(-12));
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn do_munmap_directional_object_identity() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            assert_identity_case(&[(0x1000, 0x5000)], 1, 730, 0x3000, 0x1000, Err(-12), &[0]);
            assert_identity_case(
                &[(0x1000, 0x5000)],
                2,
                731,
                0x3000,
                0x1000,
                Err(-12),
                &[1, 0],
            );
            assert_identity_case(&[(0x1000, 0x5000)], 3, 732, 0x3000, 0x1000, Ok(()), &[1, 2]);
            assert_identity_case(
                &[(0x1000, 0x5000), (0x5000, 0x9000)],
                2,
                733,
                0x3000,
                0x4000,
                Err(-12),
                &[0, 1],
            );
            assert_identity_case(
                &[(0x1000, 0x5000), (0x5000, 0x9000)],
                3,
                734,
                0x3000,
                0x4000,
                Err(-12),
                &[2, 0, 1],
            );
            assert_identity_case(
                &[(0x1000, 0x5000), (0x5000, 0x9000)],
                4,
                735,
                0x3000,
                0x4000,
                Ok(()),
                &[2, 3],
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn do_munmap_full_capacity_directional_failure() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            let mut mm = new_mm_with_order(&mut model, 740, 1, 65);
            insert_full_capacity_records(&mut mm);
            assert_eq!(mm.map_count(), MAX_VMAS);
            assert_eq!(do_munmap(&mut mm, 0x2000, 0x2000), Err(-12));
            assert_eq!(mm.map_count(), MAX_VMAS + 1);
            let ranges: Vec<(u64, u64, u64)> = snapshot(&mm)
                .iter()
                .take(3)
                .map(|v| (v.vm_start, v.vm_end, v.vm_pgoff))
                .collect();
            assert_eq!(
                ranges,
                vec![
                    (0x1000, 0x2000, 0),
                    (0x2000, 0x3000, 1),
                    (0x3000, 0x5000, 0),
                ]
            );
            let parts = mm.into_parts();
            assert_eq!(parts.slots[0], Some(object_address(740, 64, 64)));
            assert_eq!(parts.slots[1], Some(object_address(740, 64, 0)));
            assert_eq!(parts.slots[2], Some(object_address(740, 64, 1)));
            assert!(parts.slots[MAX_VMAS].is_some());
            assert!(parts.slots[MAX_VMAS + 1].is_none());
            let parts = parts.free_mm().unwrap();
            assert!(parts.slots.iter().all(|slot| slot.is_none()));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn do_munmap_full_capacity_directional_success() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            let mut mm = new_mm_with_order(&mut model, 742, 1, 66);
            insert_full_capacity_records(&mut mm);
            assert_eq!(do_munmap(&mut mm, 0x2000, 0x2000), Ok(()));
            assert_eq!(mm.map_count(), MAX_VMAS);
            let ranges: Vec<(u64, u64, u64)> = snapshot(&mm)
                .iter()
                .take(3)
                .map(|v| (v.vm_start, v.vm_end, v.vm_pgoff))
                .collect();
            assert_eq!(
                ranges,
                vec![
                    (0x1000, 0x2000, 0),
                    (0x4000, 0x5000, 1),
                    (0x5000, 0x6000, 0),
                ]
            );
            let parts = mm.into_parts();
            assert_eq!(parts.slots[0], Some(object_address(742, 64, 64)));
            assert_eq!(parts.slots[1], Some(object_address(742, 64, 65)));
            assert_eq!(parts.slots[2], Some(object_address(742, 64, 2)));
            assert!(parts.slots[MAX_VMAS].is_none());
            let parts = parts.free_mm().unwrap();
            assert!(parts.slots.iter().all(|slot| slot.is_none()));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn do_munmap_full_capacity_inline() {
    let mut mm = MmStruct::default();
    for i in 0..MAX_VMAS {
        let (start, end) = full_capacity_range(i);
        let mut record = vma(start, end);
        record.vm_file = i;
        mm.vmas[i] = Some(record);
    }
    mm.map_count = MAX_VMAS;
    assert_eq!(do_munmap(&mut mm, 0x2000, 0x2000), Ok(()));
    assert_eq!(mm.map_count, MAX_VMAS);
    let ranges: Vec<(u64, u64, u64)> = snapshot(&mm)
        .iter()
        .take(3)
        .map(|v| (v.vm_start, v.vm_end, v.vm_pgoff))
        .collect();
    assert_eq!(
        ranges,
        vec![
            (0x1000, 0x2000, 0),
            (0x4000, 0x5000, 1),
            (0x5000, 0x6000, 0),
        ]
    );
    assert!(mm.vmas[MAX_VMAS].is_none());
}

#[test]
fn do_munmap_retry_after_later_split_failure() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            let mut mm = new_mm_with_capacity(&mut model, 750, 4);
            mm.insert(vma(0x1000, 0x5000)).unwrap();
            mm.insert(vma(0x5000, 0x9000)).unwrap();
            mm.insert(vma(0x9000, 0xb000)).unwrap();

            assert_eq!(do_munmap(&mut mm, 0x3000, 0x4000), Err(-12));
            assert_eq!(mm.map_count(), 4);
            let ranges: Vec<(u64, u64, u64)> = snapshot(&mm)
                .iter()
                .map(|v| (v.vm_start, v.vm_end, v.vm_pgoff))
                .collect();
            assert_eq!(
                ranges,
                vec![
                    (0x1000, 0x3000, 0),
                    (0x3000, 0x5000, 2),
                    (0x5000, 0x9000, 0),
                    (0x9000, 0xb000, 0),
                ]
            );

            // Free the neighboring object, then retry the same range.  The
            // completed start split remains and the end split can now reuse
            // the recycled object.
            assert!(mm.unmap(3));
            assert_eq!(do_munmap(&mut mm, 0x3000, 0x4000), Ok(()));
            assert_eq!(mm.map_count(), 2);
            let ranges: Vec<(u64, u64, u64)> = snapshot(&mm)
                .iter()
                .map(|v| (v.vm_start, v.vm_end, v.vm_pgoff))
                .collect();
            assert_eq!(ranges, vec![(0x1000, 0x3000, 0), (0x7000, 0x9000, 2)]);
            let parts = mm.into_parts();
            assert_eq!(parts.slots[0], Some(object_address(750, 64, 3)));
            assert_eq!(parts.slots[1], Some(object_address(750, 64, 2)));
            assert!(parts.slots[2].is_none());
            let parts = parts.free_mm().unwrap();
            assert!(parts.slots.iter().all(|slot| slot.is_none()));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn undersized_record_geometry_is_rejected() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let mut fixture = Fixture::default();
            let mut model = fixture.seeded_model();
            model
                .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 712)
                .unwrap();
            let mut cache = vma_cache();
            cache.object_size = 32;
            cache.size = 32;
            cache.offset = 0;
            let result = SlabMmStruct::new(
                &mut model,
                &[ZONE_DMA],
                0,
                &cache,
                0,
                gfp::GFP_ALLOWED_MASK_BOOT,
                SLAB_ALLOC_DEFAULT,
                NUMA_NO_NODE,
            );
            assert!(matches!(
                result,
                Err(SlabError::RecordGeometryTooSmall(32, 32, 64))
            ));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn fixed_replacement_cannot_keep_temporary_split_slots() {
    fn map<S: VmaStore>(mm: &mut S, addr: u64, len: u64, prot: u32) -> Result<u64, i32> {
        do_mmap(
            mm,
            0,
            addr,
            len,
            prot,
            MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED | mmap::MAP_LOCKED,
            0,
            mmap::DEFAULT_MAX_MAP_COUNT,
            false,
        )
    }
    for (count, expected) in [(MAX_VMAS - 2, Ok(0x11000)), (MAX_VMAS - 1, Err(-12))] {
        let mut fixture = Fixture::default();
        let mut model = fixture.seeded_model();
        let mut slab = new_mm_with_order(&mut model, 740, 1, 128);
        let mut plain = MmStruct::default();
        for i in 0..count {
            let addr = 0x10000 + i as u64 * 0x5000;
            assert_eq!(map(&mut slab, addr, 0x3000, PROT_READ), Ok(addr));
            assert_eq!(map(&mut plain, addr, 0x3000, PROT_READ), Ok(addr));
        }
        assert_eq!(map(&mut plain, 0x11000, 0x1000, PROT_WRITE), expected);
        assert_eq!(map(&mut slab, 0x11000, 0x1000, PROT_WRITE), expected);
        assert_eq!(slab.map_count(), MAX_VMAS);
        assert_eq!(snapshot(&slab), snapshot(&plain));
        assert_eq!(slab.locked_vm, plain.locked_vm);
        assert_eq!(
            slab.locked_vm,
            3 * count as u64 - u64::from(expected.is_err())
        );
        assert_eq!(
            slab.find_vma_intersection(0x11000, 0x12000).is_some(),
            expected.is_ok()
        );
        if expected.is_err() {
            // The original protection can still merge into the neighbors.
            assert_eq!(map(&mut slab, 0x11000, 0x1000, PROT_READ), Ok(0x11000));
            assert_eq!(map(&mut plain, 0x11000, 0x1000, PROT_READ), Ok(0x11000));
            assert_eq!(slab.map_count(), count);
            assert_eq!(slab.locked_vm, 3 * count as u64);
            assert_eq!(snapshot(&slab), snapshot(&plain));
        }
    }
}
