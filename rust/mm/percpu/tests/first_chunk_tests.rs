// SPDX-License-Identifier: GPL-2.0-only

use std::alloc::{alloc, dealloc, Layout};

use list::ListHead;
use percpu::{
    alloc_area, bits_to_longs, chunk_slot, find_block_fit, find_next_bit, find_next_zero_bit,
    free_area, relocate_chunk, size_to_slot, slot_layout, test_bit, AreaError, BlockMd,
    DynamicChunk, FirstChunkGeometry, GeometryError, PcpuChunk, PerCpuArea, PerCpuArray,
    PCPU_BITMAP_BLOCK_BITS, PCPU_MIN_ALLOC_SIZE,
};

struct ChunkBuf {
    ptr: *mut u8,
    layout: Layout,
}

impl ChunkBuf {
    fn new(size: u64) -> Self {
        let layout = Layout::from_size_align(size as usize, 64).unwrap();
        // SAFETY: the layout is nonzero, aligned, and has a valid size; the
        // returned allocation is owned by this guard until drop.
        let ptr = unsafe { alloc(layout) };
        assert!(!ptr.is_null());
        Self { ptr, layout }
    }
}

impl Drop for ChunkBuf {
    fn drop(&mut self) {
        // SAFETY: this is the original allocation and layout from `new`.
        unsafe { dealloc(self.ptr, self.layout) }
    }
}

fn initialize(
    geometry: FirstChunkGeometry,
    global_empty_pages: &mut i32,
) -> (ChunkBuf, Vec<u64>, Vec<u64>, Vec<BlockMd>) {
    let chunk = ChunkBuf::new(geometry.chunk_size);
    let mut alloc_map = vec![0u64; geometry.alloc_map_words];
    let mut bound_map = vec![0u64; geometry.bound_map_words];
    let mut md_blocks = vec![BlockMd::zero(); geometry.nr_pages];
    // SAFETY: all four allocations have the exact extents and alignment
    // required by `init_first_chunk`; they remain alive in the returned
    // vectors/guard for every subsequent observation.
    unsafe {
        percpu::init_first_chunk(
            chunk.ptr.cast::<PcpuChunk>(),
            alloc_map.as_mut_ptr(),
            bound_map.as_mut_ptr(),
            md_blocks.as_mut_ptr(),
            geometry,
            core::ptr::null_mut(),
            global_empty_pages,
        )
        .unwrap();
    }
    (chunk, alloc_map, bound_map, md_blocks)
}

#[test]
fn pinned_layout_and_bits_to_longs() {
    assert_eq!(core::mem::size_of::<BlockMd>(), 32);
    assert_eq!(core::mem::size_of::<PcpuChunk>(), 128);
    assert_eq!(core::mem::align_of::<PcpuChunk>(), 64);
    assert_eq!(core::mem::offset_of!(PcpuChunk, populated), 120);
    assert_eq!(bits_to_longs(0), 0);
    assert_eq!(bits_to_longs(1), 1);
    assert_eq!(bits_to_longs(64), 1);
    assert_eq!(bits_to_longs(65), 2);
    assert_eq!(PCPU_MIN_ALLOC_SIZE, 4);
    assert_eq!(PCPU_BITMAP_BLOCK_BITS, 1024);
}

#[test]
fn reserved_and_dynamic_geometry_match_the_pinned_arithmetic() {
    let base = 0x7de0_0000u64;
    let reserved = FirstChunkGeometry::new(base + 144, 8192).unwrap();
    assert_eq!(reserved.aligned_addr, base);
    assert_eq!(reserved.start_offset, 144);
    assert_eq!(reserved.end_offset, 3952);
    assert_eq!(reserved.region_size, 12288);
    assert_eq!(reserved.region_bits, 3072);
    assert_eq!(reserved.nr_pages, 3);
    assert_eq!(reserved.chunk_size, 136);
    assert_eq!(reserved.alloc_map_size, 384);
    assert_eq!(reserved.bound_map_size, 392);
    assert_eq!(reserved.md_blocks_size, 96);
    assert_eq!(reserved.alloc_map_words, 48);
    assert_eq!(reserved.bound_map_words, 49);
    assert_eq!(reserved.populated_words, 1);

    let dynamic = FirstChunkGeometry::new(base + 8336, 32624).unwrap();
    assert_eq!(dynamic.aligned_addr, base + 8192);
    assert_eq!(dynamic.start_offset, 144);
    assert_eq!(dynamic.end_offset, 0);
    assert_eq!(dynamic.region_size, 32768);
    assert_eq!(dynamic.region_bits, 8192);
    assert_eq!(dynamic.nr_pages, 8);
    assert_eq!(dynamic.chunk_size, 136);
    assert_eq!(dynamic.alloc_map_size, 1024);
    assert_eq!(dynamic.bound_map_size, 1032);
    assert_eq!(dynamic.md_blocks_size, 256);
    assert_eq!(dynamic.alloc_map_words, 128);
    assert_eq!(dynamic.bound_map_words, 129);
    assert_eq!(dynamic.populated_words, 1);
}

#[test]
fn geometry_rejects_overflow_and_preserves_zero_region() {
    assert_eq!(
        FirstChunkGeometry::new(0, i32::MAX as u64 + 1),
        Err(GeometryError::MapSizeTooLarge)
    );
    let high = FirstChunkGeometry::new(u64::MAX, 1).unwrap();
    assert_eq!(high.aligned_addr, u64::MAX - 4095);
    assert_eq!(high.start_offset, 4095);

    let zero = FirstChunkGeometry::new(0x1000, 0).unwrap();
    assert_eq!(zero.region_size, 0);
    assert_eq!(zero.nr_pages, 0);
    assert_eq!(zero.region_bits, 0);
    assert_eq!(zero.chunk_size, 128);
    assert_eq!(zero.alloc_map_size, 0);
    assert_eq!(zero.bound_map_size, 8);
    assert_eq!(zero.md_blocks_size, 0);
}

#[test]
fn reserved_chunk_initializes_real_bitmap_and_metadata() {
    let geometry = FirstChunkGeometry::new(0x7de0_0000 + 144, 8192).unwrap();
    let mut global_empty_pages = 0;
    let (chunk, alloc_map, bound_map, md_blocks) = initialize(geometry, &mut global_empty_pages);
    // SAFETY: the guard and vectors own the initialized objects for this
    // entire observation scope.
    let chunk_ref = unsafe { &*chunk.ptr.cast::<PcpuChunk>() };
    assert_eq!(chunk_ref.base_addr, 0x7de0_0000);
    assert_eq!(chunk_ref.free_bytes, 8192);
    assert_eq!(chunk_ref.start_offset, 144);
    assert_eq!(chunk_ref.end_offset, 3952);
    assert_eq!(chunk_ref.nr_pages, 3);
    assert_eq!(chunk_ref.nr_populated, 3);
    assert_eq!(chunk_ref.nr_empty_pop_pages, 1);
    assert!(chunk_ref.immutable);
    assert!(!chunk_ref.isolated);
    assert_eq!(chunk_ref.chunk_md.first_free, 36);
    assert_eq!(chunk_ref.chunk_md.contig_hint, 2048);
    assert_eq!(chunk_ref.chunk_md.contig_hint_start, 36);
    assert_eq!(chunk_ref.chunk_md.left_free, 3072);
    assert_eq!(chunk_ref.chunk_md.right_free, 3036);
    assert_eq!(chunk_ref.chunk_md.nr_bits, 3072);
    assert_eq!(md_blocks[0].first_free, 36);
    assert_eq!(md_blocks[0].contig_hint, 988);
    assert_eq!(md_blocks[0].right_free, 988);
    assert_eq!(md_blocks[1].contig_hint, 1024);
    assert_eq!(md_blocks[1].left_free, 1024);
    assert_eq!(md_blocks[1].right_free, 1024);
    assert_eq!(md_blocks[2].contig_hint, 36);
    assert_eq!(md_blocks[2].left_free, 36);

    for bit in 0..36 {
        assert!(test_bit(&alloc_map, bit));
    }
    assert!(!test_bit(&alloc_map, 36));
    for bit in 2084..3072 {
        assert!(test_bit(&alloc_map, bit));
    }
    assert!(!test_bit(&alloc_map, 2083));
    for bit in [0, 36, 2084, 3072] {
        assert!(test_bit(&bound_map, bit));
    }
    assert_eq!(find_next_zero_bit(&alloc_map, 3072, 0), 36);
    assert_eq!(find_next_bit(&alloc_map, 3072, 36), 2084);
    // SAFETY: the populated array is the trailing allocation in `chunk`.
    let populated = unsafe { (*chunk.ptr.cast::<PcpuChunk>()).populated_ptr() };
    assert_eq!(unsafe { *populated }, 0x7);
    // The reserved chunk is not the global reserved pointer during its own
    // initialization, so its two newly nonempty pages adjust the transient
    // global count just as the pinned early-boot path does.
    assert_eq!(global_empty_pages, -2);
}

#[test]
fn dynamic_chunk_initializes_real_bitmap_and_metadata() {
    let geometry = FirstChunkGeometry::new(0x7de0_0000 + 8336, 32624).unwrap();
    let mut global_empty_pages = 0;
    let (chunk, alloc_map, bound_map, md_blocks) = initialize(geometry, &mut global_empty_pages);
    // SAFETY: the guard and vectors own the initialized objects for this
    // entire observation scope.
    let chunk_ref = unsafe { &*chunk.ptr.cast::<PcpuChunk>() };
    assert_eq!(chunk_ref.base_addr, 0x7de0_2000);
    assert_eq!(chunk_ref.free_bytes, 32624);
    assert_eq!(chunk_ref.start_offset, 144);
    assert_eq!(chunk_ref.end_offset, 0);
    assert_eq!(chunk_ref.nr_pages, 8);
    assert_eq!(chunk_ref.nr_empty_pop_pages, 7);
    assert_eq!(chunk_ref.chunk_md.first_free, 36);
    assert_eq!(chunk_ref.chunk_md.contig_hint, 8156);
    assert_eq!(chunk_ref.chunk_md.contig_hint_start, 36);
    assert_eq!(chunk_ref.chunk_md.left_free, 8192);
    assert_eq!(chunk_ref.chunk_md.right_free, 8156);
    assert_eq!(md_blocks.len(), 8);
    assert_eq!(md_blocks[0].contig_hint, 988);
    for block in &md_blocks[1..] {
        assert_eq!(block.contig_hint, 1024);
        assert_eq!(block.left_free, 1024);
        assert_eq!(block.right_free, 1024);
    }
    for bit in 0..36 {
        assert!(test_bit(&alloc_map, bit));
    }
    assert!(!test_bit(&alloc_map, 36));
    assert!(test_bit(&bound_map, 0));
    assert!(test_bit(&bound_map, 36));
    // SAFETY: the populated array is the trailing allocation in `chunk`.
    let populated = unsafe { (*chunk.ptr.cast::<PcpuChunk>()).populated_ptr() };
    assert_eq!(unsafe { *populated }, 0xff);
    assert_eq!(global_empty_pages, -1);
}

#[test]
fn zero_region_initialization_does_not_form_null_slices() {
    let geometry = FirstChunkGeometry::new(0x1000, 0).unwrap();
    let mut global_empty_pages = 17;
    let (chunk, _, _, _) = initialize(geometry, &mut global_empty_pages);
    // SAFETY: the zero-length auxiliary vectors are valid empty allocations;
    // the chunk guard owns the object.
    let chunk_ref = unsafe { &*chunk.ptr.cast::<PcpuChunk>() };
    assert_eq!(chunk_ref.nr_pages, 0);
    assert_eq!(chunk_ref.nr_empty_pop_pages, 0);
    assert_eq!(chunk_ref.chunk_md.nr_bits, 0);
    assert_eq!(global_empty_pages, 17);
}

#[test]
fn slot_layout_and_relocation_publish_real_list_links() {
    assert_eq!(size_to_slot(0), 1);
    assert_eq!(size_to_slot(524288), 17);
    assert_eq!(slot_layout(524288), Some((18, 19, 20, 21)));

    let geometry = FirstChunkGeometry::new(0x7de0_0000 + 8336, 32624).unwrap();
    let mut global_empty_pages = 0;
    let (chunk, _, _, _) = initialize(geometry, &mut global_empty_pages);
    let (sidelined, free_slot, _, nr_slots) = slot_layout(524288).unwrap();
    assert_eq!(sidelined, 18);
    // SAFETY: the chunk is live and exclusively owned by the guard.
    let nslot = chunk_slot(
        unsafe { &*chunk.ptr.cast::<PcpuChunk>() },
        524288,
        free_slot,
    );
    assert_eq!(nslot, 12);

    let mut lists = vec![ListHead::new(); nr_slots as usize];
    for head in &mut lists {
        head.init();
    }
    let entry_addr = unsafe { core::ptr::addr_of!((*chunk.ptr.cast::<PcpuChunk>()).list) as u64 };
    let head_addr = unsafe { lists.as_mut_ptr().add(nslot as usize) as u64 };
    // SAFETY: the chunk and all 21 slot heads are live, aligned, and
    // exclusively owned for this single-threaded relocation.
    unsafe {
        relocate_chunk(
            chunk.ptr.cast::<PcpuChunk>(),
            lists.as_mut_ptr(),
            nr_slots,
            524288,
            free_slot,
            core::ptr::null_mut(),
            -1,
        );
    }
    let head = &lists[nslot as usize];
    assert_eq!(head.next, entry_addr);
    assert_eq!(head.prev, entry_addr);
    // SAFETY: the entry remains owned by the chunk guard.
    let entry = unsafe { &*(entry_addr as *const ListHead) };
    assert_eq!(entry.next, head_addr);
    assert_eq!(entry.prev, head_addr);
}

type DynamicAreaFixture = (
    ChunkBuf,
    Vec<u64>,
    Vec<u64>,
    Vec<BlockMd>,
    Vec<ListHead>,
    i32,
    u32,
    u32,
);

fn dynamic_area_fixture() -> DynamicAreaFixture {
    let geometry = FirstChunkGeometry::new(0x7de0_0000 + 8336, 32624).unwrap();
    let mut global_empty_pages = 0;
    let (chunk, alloc_map, bound_map, md_blocks) = initialize(geometry, &mut global_empty_pages);
    let (_, free_slot, _, nr_slots) = slot_layout(524288).unwrap();
    let mut lists = vec![ListHead::new(); nr_slots as usize];
    for head in &mut lists {
        head.init();
    }
    // Publish the chunk in its computed slot before exercising list search.
    unsafe {
        relocate_chunk(
            chunk.ptr.cast::<PcpuChunk>(),
            lists.as_mut_ptr(),
            nr_slots,
            524288,
            free_slot,
            core::ptr::null_mut(),
            -1,
        );
    }
    (
        chunk,
        alloc_map,
        bound_map,
        md_blocks,
        lists,
        global_empty_pages,
        free_slot,
        nr_slots,
    )
}

#[test]
fn dynamic_area_allocates_zeroed_geometry_and_retries_after_free() {
    let (
        chunk,
        alloc_map,
        _bound_map,
        _md_blocks,
        mut lists,
        mut global_empty_pages,
        free_slot,
        nr_slots,
    ) = dynamic_area_fixture();
    let chunk_ptr = chunk.ptr.cast::<PcpuChunk>();
    // SAFETY: all fixture objects remain alive for the complete operation;
    // the maps and slot list are disjoint and exclusively owned here.
    let start = unsafe { find_block_fit(chunk_ptr, 8, 8, false) }.unwrap();
    assert_eq!(start, 36);
    let off = unsafe {
        alloc_area(
            chunk_ptr,
            8,
            8,
            start,
            524288,
            free_slot,
            lists.as_mut_ptr(),
            nr_slots,
            core::ptr::null_mut(),
            &mut global_empty_pages,
        )
    }
    .unwrap();
    assert_eq!(off, 144);
    // SAFETY: the initialized chunk and maps remain live for inspection.
    let chunk_ref = unsafe { &*chunk_ptr };
    assert_eq!(chunk_ref.free_bytes, 32624 - 32);
    assert!(test_bit(&alloc_map, 36));
    assert!(!test_bit(&alloc_map, 44));
    assert_eq!(chunk_ref.chunk_md.first_free, 44);

    // A different alignment must produce a distinct aligned area.
    let start2 = unsafe { find_block_fit(chunk_ptr, 8, 64, false) }.unwrap();
    let off2 = unsafe {
        alloc_area(
            chunk_ptr,
            8,
            64,
            start2,
            524288,
            free_slot,
            lists.as_mut_ptr(),
            nr_slots,
            core::ptr::null_mut(),
            &mut global_empty_pages,
        )
    }
    .unwrap();
    assert_ne!(off2, off);
    assert_eq!(off2 % 64, 0);

    // Free the first area, then allocate the same request again.  The
    // boundary map remains as the pinned allocator leaves it; the allocation
    // map and byte count are restored.
    let freed = unsafe {
        free_area(
            chunk_ptr,
            off,
            524288,
            free_slot,
            lists.as_mut_ptr(),
            nr_slots,
            core::ptr::null_mut(),
            &mut global_empty_pages,
        )
    }
    .unwrap();
    assert_eq!(freed, 32);
    assert!(!test_bit(&alloc_map, 36));
    assert_eq!(unsafe { &*chunk_ptr }.free_bytes, 32624 - 32);
    let retry_start = unsafe { find_block_fit(chunk_ptr, 8, 8, false) }.unwrap();
    let retry_off = unsafe {
        alloc_area(
            chunk_ptr,
            8,
            8,
            retry_start,
            524288,
            free_slot,
            lists.as_mut_ptr(),
            nr_slots,
            core::ptr::null_mut(),
            &mut global_empty_pages,
        )
    }
    .unwrap();
    assert_eq!(retry_off, off);

    // An interior non-boundary free is rejected without changing the map.
    let before = alloc_map.clone();
    let invalid = unsafe {
        free_area(
            chunk_ptr,
            8,
            524288,
            free_slot,
            lists.as_mut_ptr(),
            nr_slots,
            core::ptr::null_mut(),
            &mut global_empty_pages,
        )
    }
    .unwrap();
    assert_eq!(invalid, 0);
    assert_eq!(alloc_map, before);
}

#[test]
fn dynamic_area_rejects_an_oversized_request_without_mutation() {
    let (
        chunk,
        alloc_map,
        _bound_map,
        _md_blocks,
        mut lists,
        mut global_empty_pages,
        free_slot,
        nr_slots,
    ) = dynamic_area_fixture();
    let chunk_ptr = chunk.ptr.cast::<PcpuChunk>();
    let before = alloc_map.clone();
    let result = unsafe {
        alloc_area(
            chunk_ptr,
            8193,
            8,
            36,
            524288,
            free_slot,
            lists.as_mut_ptr(),
            nr_slots,
            core::ptr::null_mut(),
            &mut global_empty_pages,
        )
    };
    assert_eq!(result, Err(AreaError::NoSpace));
    assert_eq!(alloc_map, before);
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DynamicObject([u64; 4]);

#[test]
fn dynamic_array_addresses_real_per_cpu_objects() {
    let mut backing = [DynamicObject([0; 4]); 4];
    let offsets = [0u64, 32, 64, 96];
    let area = unsafe {
        PerCpuArea::new(
            0x1000,
            backing.as_mut_ptr() as u64,
            offsets.as_ptr() as u64,
            0,
            4,
            32,
            0x2000,
            144,
        )
    };
    let mut array = PerCpuArray::new([DynamicObject([0; 4]); 4]);
    array.try_set_area(area).unwrap();
    array[2].0[0] = 0x1122_3344_5566_7788;

    assert_eq!(array[2].0[0], 0x1122_3344_5566_7788);
    assert_eq!(array.iter().count(), 4);
    let second = array.ptr(1);
    let _area = array.take_area().unwrap();
    assert_eq!(second, backing.as_ptr().wrapping_add(1));
    assert_eq!(backing[2].0[0], 0x1122_3344_5566_7788);
}

#[test]
fn dynamic_chunk_zeroes_every_cpu_and_releases_the_same_area() {
    let (
        chunk,
        _alloc_map,
        _bound_map,
        _md_blocks,
        mut lists,
        mut global_empty_pages,
        free_slot,
        nr_slots,
    ) = dynamic_area_fixture();
    let chunk_ptr = chunk.ptr.cast::<PcpuChunk>();
    let backing = ChunkBuf::new(4 * 524288 + 4096);
    unsafe { core::ptr::write_bytes(backing.ptr, 0xa5, backing.layout.size()) };
    // The fixture's bitmap geometry is independent of the absolute base;
    // point it at real host backing so the zeroing probe is reachable.
    unsafe { (*chunk_ptr).base_addr = backing.ptr as u64 };
    let offsets = [0u64, 524288, 1_048_576, 1_572_864];
    let mut dynamic = unsafe {
        DynamicChunk::new(
            chunk_ptr,
            core::ptr::null_mut(),
            lists.as_mut_ptr(),
            nr_slots,
            free_slot,
            524288,
            offsets.as_ptr() as u64,
            524288,
            4,
            backing.ptr as u64,
            0x100000,
            &mut global_empty_pages,
        )
    };
    let area = unsafe { dynamic.alloc(32, 8, false, 0xcc0) }
        .unwrap()
        .expect("the first dynamic area fits");
    assert_eq!(area.off(), 144);
    assert_eq!(area.size(), 32);
    assert_eq!(area.nr_cpus(), 4);
    for cpu in 0..4 {
        let address = area.cpu_addr(cpu).unwrap() as *const u8;
        for index in 0..32 {
            assert_eq!(unsafe { *address.add(index) }, 0, "cpu {cpu} byte {index}");
        }
    }
    assert_eq!(area.cpu_addr(1).unwrap(), backing.ptr as u64 + 524288 + 144);
    unsafe { dynamic.free(&area) }.unwrap();
    assert_eq!(unsafe { &*chunk_ptr }.free_bytes, 32624);
}

#[test]
fn attachment_preflights_all_slots_before_writing() {
    use percpu::PerCpuAreaError::*;
    for (count, bytes, stride, expected) in [
        (1, 8, 8, CpuOutOfRange),
        (2, 7, 8, ObjectTooLarge),
        (2, 8, 9, Misaligned),
    ] {
        let mut backing = [77u64; 3];
        // SAFETY: two disjoint byte ranges fit even at stride nine. The
        // backing outlives the array and is untouched until rejection.
        let area = unsafe {
            PerCpuArea::new(
                1,
                backing.as_mut_ptr() as u64,
                0,
                stride,
                count,
                bytes,
                2,
                0,
            )
        };
        let mut array = PerCpuArray::new([9u64, 17]);
        let (area, error) = array.try_set_area(area).unwrap_err();
        assert_eq!((area.token(), error), (1, expected));
        assert!(!array.is_dynamic());
        assert_eq!(array[1], 17);
        assert_eq!(backing, [77; 3]);
    }
}

#[test]
fn attachment_initializes_typed_slots_in_cpu_order() {
    let mut backing = [0u64; 3];
    let offsets = [16u64, 0, 8];
    // SAFETY: the live, immutable offsets select distinct, writable u64s.
    let area = unsafe {
        PerCpuArea::new(
            1,
            backing.as_mut_ptr() as u64,
            offsets.as_ptr() as u64,
            0,
            3,
            8,
            2,
            0,
        )
    };
    let mut array = PerCpuArray::new([9u64, 17, 21]);
    array.try_set_area(area).unwrap();
    assert_eq!(array[1], 17);
    array[0] = 42;
    let area = array.take_area().unwrap();
    assert_eq!(area.token(), 1);
    assert_eq!(array[0], 42);
    array.try_set_area(area).unwrap();
    assert_eq!(array[0], 42);
    let _area = array.take_area().unwrap();
    assert_eq!(backing, [17, 21, 42]);
}

#[test]
fn attachment_materializes_nonzero_values_in_zeroed_storage() {
    use core::num::NonZeroU64;
    let mut backing = [0u64; 2];
    // SAFETY: both slots are live, disjoint and writable. They do not
    // contain valid NonZeroU64 values until attachment initializes them.
    let area = unsafe { PerCpuArea::new(1, backing.as_mut_ptr() as u64, 0, 8, 2, 8, 2, 0) };
    let mut array = PerCpuArray::new([NonZeroU64::new(5).unwrap(); 2]);
    array.try_set_area(area).unwrap();
    assert_eq!(array[0].get(), 5);
    assert_eq!(array[1].get(), 5);
}

#[test]
fn reserved_allocation_bypasses_normal_chunk_reintegration() {
    let geometry = FirstChunkGeometry::new(0x7de0_0000 + 8336, 32624).unwrap();
    let mut empty = 0;
    let (chunk, _alloc, _bound, _blocks) = initialize(geometry, &mut empty);
    let (_, free_slot, _, nr_slots) = slot_layout(524288).unwrap();
    let mut lists = vec![ListHead::new(); nr_slots as usize];
    for head in &mut lists {
        head.init();
    }
    let ptr = chunk.ptr.cast::<PcpuChunk>();
    let backing = ChunkBuf::new(524288);
    // SAFETY: the private unlisted chunk, maps and storage remain live
    // through free. Mark it isolated to expose any unintended list update.
    unsafe {
        (*ptr).base_addr = backing.ptr as u64;
        (*ptr).isolated = true;
        let mut dynamic = DynamicChunk::new(
            core::ptr::null_mut(),
            ptr,
            lists.as_mut_ptr(),
            nr_slots,
            free_slot,
            524288,
            0,
            524288,
            1,
            backing.ptr as u64,
            0x100000,
            &mut empty,
        );
        let before = empty;
        let area = dynamic.alloc(32, 8, true, 0xcc0).unwrap().unwrap();
        assert!((*ptr).isolated);
        assert_eq!(empty, before);
        dynamic.free(&area).unwrap();
        assert_eq!(empty, before);
    }
}
