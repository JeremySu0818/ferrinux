// SPDX-License-Identifier: GPL-2.0-only

use std::alloc::{alloc, dealloc, Layout};

use list::ListHead;
use percpu::{
    bits_to_longs, chunk_slot, find_next_bit, find_next_zero_bit, relocate_chunk, size_to_slot,
    slot_layout, test_bit, BlockMd, FirstChunkGeometry, GeometryError, PcpuChunk,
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
