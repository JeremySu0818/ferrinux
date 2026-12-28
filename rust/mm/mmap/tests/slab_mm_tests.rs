// SPDX-License-Identifier: GPL-2.0-only
//! SlabMmStruct pins: sorted backed VMA insertion, find/intersection,
//! overlap and range failures, exhaustion, and unmap recycling.

use buddy::{
    BuddyObjModel, MIGRATE_UNMOVABLE, MemmapSpan, NR_SECTION_ROOTS, PageArena, SectionTable,
    ZONE_DMA, zone_spans,
};
use memblock::RegionList;
use mmap::slab_mm::{SlabMmStruct, deserialize, serialize};
use mmap::{
    MADV_RANDOM, MADV_REMOVE, MADV_SEQUENTIAL, MAP_ANONYMOUS, MAP_FIXED, MAP_PRIVATE, MAX_VMAS,
    MREMAP_MAYMOVE, MmStruct, PROT_READ, PROT_WRITE, VM_READ, VmArea, VmaStore, do_brk, do_madvise,
    do_mlock, do_mmap, do_mprotect, do_mremap, do_munlock, do_munmap, get_unmapped_area,
    mmap_region, remap_file_pages,
};
use slub::cache::KmemCache;
use slub::geometry::KmemCacheOrderObjects;
use slub::gfp;
use slub::slab::{NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};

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

fn vma(start: u64, end: u64) -> VmArea {
    VmArea {
        vm_start: start,
        vm_end: end,
        vm_flags: VM_READ,
        vm_pgoff: 0,
        vm_file: 0,
        allocated: true,
    }
}

#[test]
fn record_roundtrip() {
    let mut v = vma(0x1000, 0x5000);
    v.vm_pgoff = 0x42;
    v.vm_file = 9;
    assert_eq!(deserialize(&serialize(&v)), v);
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
            parts.free_mm().unwrap();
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

fn snapshot<S: VmaStore>(mm: &S) -> Vec<VmArea> {
    let mut out = Vec::new();
    mm.for_each_vma(&mut |v| out.push(*v));
    out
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

            // MADV_REMOVE unmaps via do_munmap.
            assert_eq!(do_madvise(&mut plain, t1, 0x1000, MADV_REMOVE), Ok(()));
            assert_eq!(do_madvise(&mut backed, t2, 0x1000, MADV_REMOVE), Ok(()));
            assert_eq!(snapshot(&plain), snapshot(&backed), "MADV_REMOVE");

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
