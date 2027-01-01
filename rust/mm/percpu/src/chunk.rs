// SPDX-License-Identifier: GPL-2.0-only
//! First-chunk representation and geometry for the per-CPU allocator.
//!
//! The C structures are mirrored with their pinned x86-64 layout.  In
//! particular, `pcpu_chunk` has a 64-byte-aligned `base_addr`, a flexible
//! `populated` array at offset 120, and a 128-byte `sizeof` including trailing
//! alignment.  The Rust zero-length array is only a pointer anchor; all access
//! to the trailing storage is raw and must be bounded by the allocation size.

use list::ListHead;

pub const PAGE_SIZE: u64 = 4096;
pub const PCPU_MIN_ALLOC_SIZE: u64 = 4;
pub const PCPU_BITMAP_BLOCK_SIZE: u64 = PAGE_SIZE;
pub const PCPU_BITMAP_BLOCK_BITS: usize = (PCPU_BITMAP_BLOCK_SIZE / PCPU_MIN_ALLOC_SIZE) as usize;
pub const BITS_PER_LONG: usize = 64;
pub const PCPU_SLOT_BASE_SHIFT: u32 = 5;

/// `struct pcpu_block_md` from mm/percpu-internal.h.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockMd {
    pub scan_hint: i32,
    pub scan_hint_start: i32,
    pub contig_hint: i32,
    pub contig_hint_start: i32,
    pub left_free: i32,
    pub right_free: i32,
    pub first_free: i32,
    pub nr_bits: i32,
}

impl BlockMd {
    pub const fn zero() -> Self {
        Self {
            scan_hint: 0,
            scan_hint_start: 0,
            contig_hint: 0,
            contig_hint_start: 0,
            left_free: 0,
            right_free: 0,
            first_free: 0,
            nr_bits: 0,
        }
    }

    /// `pcpu_init_md_block`: the allocation is zeroed before this constructor,
    /// so the two hint-start fields retain their zero initializers.
    pub const fn new(nr_bits: i32) -> Self {
        Self {
            scan_hint: 0,
            scan_hint_start: 0,
            contig_hint: nr_bits,
            contig_hint_start: 0,
            left_free: nr_bits,
            right_free: nr_bits,
            first_free: 0,
            nr_bits,
        }
    }

    /// `pcpu_block_update` (mm/percpu.c:630-694).
    pub fn update(&mut self, start: i32, end: i32) {
        let contig = end - start;
        self.first_free = self.first_free.min(start);
        if start == 0 {
            self.left_free = contig;
        }
        if end == self.nr_bits {
            self.right_free = contig;
        }

        if contig > self.contig_hint {
            if start > self.contig_hint_start {
                if self.contig_hint > self.scan_hint {
                    self.scan_hint_start = self.contig_hint_start;
                    self.scan_hint = self.contig_hint;
                } else if start < self.scan_hint_start {
                    self.scan_hint = 0;
                }
            } else {
                self.scan_hint = 0;
            }
            self.contig_hint_start = start;
            self.contig_hint = contig;
        } else if contig == self.contig_hint {
            if self.contig_hint_start != 0
                && (start == 0 || start.trailing_zeros() > self.contig_hint_start.trailing_zeros())
            {
                self.contig_hint_start = start;
                if start < self.scan_hint_start && self.contig_hint > self.scan_hint {
                    self.scan_hint = 0;
                }
            } else if start > self.scan_hint_start || self.contig_hint > self.scan_hint {
                self.scan_hint_start = start;
                self.scan_hint = contig;
            }
        } else if start < self.contig_hint_start
            && (contig > self.scan_hint
                || (contig == self.scan_hint && start > self.scan_hint_start))
        {
            self.scan_hint_start = start;
            self.scan_hint = contig;
        }
    }
}

/// `struct pcpu_chunk` for the pinned x86-64 configuration (no PERCPU_STATS,
/// MEMCG, or MEM_ALLOC_PROFILING extensions).  The zero-length `populated`
/// member anchors the flexible array without giving it a fabricated extent.
#[repr(C, align(64))]
pub struct PcpuChunk {
    pub list: ListHead,
    pub free_bytes: i32,
    pub chunk_md: BlockMd,
    pub bound_map: u64,
    pub base_addr: u64,
    pub alloc_map: u64,
    pub md_blocks: u64,
    pub data: u64,
    pub immutable: bool,
    pub isolated: bool,
    pub start_offset: i32,
    pub end_offset: i32,
    pub nr_pages: i32,
    pub nr_populated: i32,
    pub nr_empty_pop_pages: i32,
    pub populated: [u64; 0],
}

impl PcpuChunk {
    pub const fn zero() -> Self {
        Self {
            list: ListHead::new(),
            free_bytes: 0,
            chunk_md: BlockMd::zero(),
            bound_map: 0,
            base_addr: 0,
            alloc_map: 0,
            md_blocks: 0,
            data: 0,
            immutable: false,
            isolated: false,
            start_offset: 0,
            end_offset: 0,
            nr_pages: 0,
            nr_populated: 0,
            nr_empty_pop_pages: 0,
            populated: [],
        }
    }

    /// Address of the flexible `populated` storage.  The caller must provide
    /// exactly `bits_to_longs(nr_pages)` words of trailing allocation.
    pub fn populated_ptr(&mut self) -> *mut u64 {
        core::ptr::addr_of_mut!(self.populated).cast::<u64>()
    }
}

const _: () = assert!(core::mem::size_of::<BlockMd>() == 32);
const _: () = assert!(core::mem::size_of::<ListHead>() == 16);
const _: () = assert!(core::mem::size_of::<PcpuChunk>() == 128);
const _: () = assert!(core::mem::align_of::<PcpuChunk>() == 64);
const _: () = assert!(core::mem::offset_of!(PcpuChunk, populated) == 120);

/// `BITS_TO_LONGS` without an overflowing `bits + 63` intermediate.
pub const fn bits_to_longs(bits: u64) -> u64 {
    bits.div_ceil(BITS_PER_LONG as u64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeometryError {
    MapSizeTooLarge,
    RegionTooLarge,
    Overflow,
}

/// The region and allocation sizes computed by `pcpu_alloc_first_chunk`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirstChunkGeometry {
    pub aligned_addr: u64,
    pub start_offset: i32,
    pub end_offset: i32,
    pub region_size: u64,
    pub region_bits: usize,
    pub nr_pages: usize,
    pub map_size: u64,
    pub chunk_size: u64,
    pub alloc_map_size: u64,
    pub bound_map_size: u64,
    pub md_blocks_size: u64,
    pub alloc_map_words: usize,
    pub bound_map_words: usize,
    pub populated_words: usize,
}

impl FirstChunkGeometry {
    pub fn new(tmp_addr: u64, map_size: u64) -> Result<Self, GeometryError> {
        if map_size > i32::MAX as u64 {
            return Err(GeometryError::MapSizeTooLarge);
        }
        let aligned_addr = tmp_addr & !(PAGE_SIZE - 1);
        let start_offset = tmp_addr - aligned_addr;
        let unaligned_region = start_offset
            .checked_add(map_size)
            .ok_or(GeometryError::Overflow)?;
        let region_size = unaligned_region
            .checked_add(PAGE_SIZE - 1)
            .ok_or(GeometryError::Overflow)?
            / PAGE_SIZE
            * PAGE_SIZE;
        let nr_pages = region_size / PAGE_SIZE;
        if nr_pages > i32::MAX as u64 {
            return Err(GeometryError::RegionTooLarge);
        }
        let region_bits = nr_pages
            .checked_mul(PCPU_BITMAP_BLOCK_BITS as u64)
            .ok_or(GeometryError::Overflow)?;
        if region_bits > i32::MAX as u64 {
            return Err(GeometryError::RegionTooLarge);
        }
        let end_offset = region_size as i128 - start_offset as i128 - map_size as i128;
        if end_offset < i32::MIN as i128 || end_offset > i32::MAX as i128 {
            return Err(GeometryError::RegionTooLarge);
        }

        let populated_words = bits_to_longs(nr_pages);
        let alloc_map_words = bits_to_longs(region_bits);
        let bound_map_words = bits_to_longs(region_bits + 1);
        let chunk_size = (core::mem::size_of::<PcpuChunk>() as u64)
            .checked_add(
                populated_words
                    .checked_mul(core::mem::size_of::<u64>() as u64)
                    .ok_or(GeometryError::Overflow)?,
            )
            .ok_or(GeometryError::Overflow)?;
        let alloc_map_size = alloc_map_words
            .checked_mul(core::mem::size_of::<u64>() as u64)
            .ok_or(GeometryError::Overflow)?;
        let bound_map_size = bound_map_words
            .checked_mul(core::mem::size_of::<u64>() as u64)
            .ok_or(GeometryError::Overflow)?;
        let md_blocks_size = nr_pages
            .checked_mul(core::mem::size_of::<BlockMd>() as u64)
            .ok_or(GeometryError::Overflow)?;

        Ok(Self {
            aligned_addr,
            start_offset: start_offset as i32,
            end_offset: end_offset as i32,
            region_size,
            region_bits: region_bits as usize,
            nr_pages: nr_pages as usize,
            map_size,
            chunk_size,
            alloc_map_size,
            bound_map_size,
            md_blocks_size,
            alloc_map_words: alloc_map_words as usize,
            bound_map_words: bound_map_words as usize,
            populated_words: populated_words as usize,
        })
    }
}

/// `__pcpu_size_to_slot` (mm/percpu.c:229-233).  `fls(0)` is zero; the
/// signed intermediate is clamped to slot one exactly as in the C `max`.
pub fn size_to_slot(size: u64) -> u32 {
    let highbit = if size == 0 {
        0
    } else {
        (u64::BITS - size.leading_zeros()) as i32
    };
    let slot = highbit - PCPU_SLOT_BASE_SHIFT as i32 + 2;
    if slot < 1 {
        1
    } else {
        slot as u32
    }
}

/// The four slot numbers derived from `pcpu_unit_size` in
/// `pcpu_setup_first_chunk` (:2691-2694).
pub fn slot_layout(unit_size: u64) -> Option<(u32, u32, u32, u32)> {
    let sidelined = size_to_slot(unit_size).checked_add(1)?;
    let free = sidelined.checked_add(1)?;
    let to_depopulate = free.checked_add(1)?;
    let nr_slots = to_depopulate.checked_add(1)?;
    Some((sidelined, free, to_depopulate, nr_slots))
}

/// `pcpu_chunk_slot` (:242-251).
pub fn chunk_slot(chunk: &PcpuChunk, unit_size: u64, free_slot: u32) -> u32 {
    if chunk.free_bytes < PCPU_MIN_ALLOC_SIZE as i32 || chunk.chunk_md.contig_hint == 0 {
        return 0;
    }
    let size = chunk.chunk_md.contig_hint as u64 * PCPU_MIN_ALLOC_SIZE;
    if size == unit_size {
        free_slot
    } else {
        size_to_slot(size)
    }
}

/// `chunk_struct_size` from `pcpu_setup_first_chunk` (:2680-2681).
pub fn chunk_struct_size(unit_pages: u64) -> u64 {
    core::mem::size_of::<PcpuChunk>() as u64
        + bits_to_longs(unit_pages) * core::mem::size_of::<u64>() as u64
}

unsafe fn list_move(entry: *mut ListHead, head: *mut ListHead, tail: bool) {
    let next = (*entry).next;
    let prev = (*entry).prev;
    (*(prev as *mut ListHead)).next = next;
    (*(next as *mut ListHead)).prev = prev;

    if tail {
        let head_prev = (*head).prev;
        (*(head_prev as *mut ListHead)).next = entry as u64;
        (*entry).prev = head_prev;
        (*entry).next = head as u64;
        (*head).prev = entry as u64;
    } else {
        let head_next = (*head).next;
        (*(head_next as *mut ListHead)).prev = entry as u64;
        (*entry).next = head_next;
        (*entry).prev = head as u64;
        (*head).next = entry as u64;
    }
}

/// `pcpu_chunk_relocate` for an already initialized chunk and its slot-list
/// array.  The reserved chunk is deliberately never linked into a slot.
///
/// # Safety
/// `chunk` and every slot head must be live, exclusively owned list objects;
/// `lists` must have `nr_slots` consecutive `ListHead` elements.  The caller
/// must uphold the early-boot single-threaded list invariant.
pub unsafe fn relocate_chunk(
    chunk: *mut PcpuChunk,
    lists: *mut ListHead,
    nr_slots: u32,
    unit_size: u64,
    free_slot: u32,
    reserved_chunk: *mut PcpuChunk,
    oslot: i32,
) {
    if (*chunk).isolated {
        return;
    }
    let nslot = chunk_slot(&*chunk, unit_size, free_slot);
    assert!(nslot < nr_slots, "per-CPU chunk slot out of bounds");
    if oslot != nslot as i32 && chunk != reserved_chunk {
        let entry = core::ptr::addr_of_mut!((*chunk).list);
        let head = lists.add(nslot as usize);
        list_move(entry, head, oslot >= nslot as i32);
    }
}

/// Move a chunk to the front or tail of one slot, preserving the reserved
/// chunk's unlisted invariant.  This is the pinned `__pcpu_chunk_move`
/// primitive used by failed-fit sidelining.
///
/// # Safety
/// The chunk and all slot heads must be live, aligned, and exclusively owned.
pub unsafe fn move_chunk(
    chunk: *mut PcpuChunk,
    lists: *mut ListHead,
    nr_slots: u32,
    slot: u32,
    reserved_chunk: *mut PcpuChunk,
    front: bool,
) {
    assert!(slot < nr_slots, "per-CPU chunk slot out of bounds");
    if chunk == reserved_chunk {
        return;
    }
    let entry = core::ptr::addr_of_mut!((*chunk).list);
    let head = lists.add(slot as usize);
    list_move(entry, head, !front);
}

/// Set a range of bits in a bitmap.  The safe slice boundary makes the range
/// checked; raw payload callers form the slice only from their allocation.
pub fn bitmap_set(map: &mut [u64], start: usize, bits: usize) {
    let end = start.checked_add(bits).expect("bitmap range overflow");
    assert!(
        end <= map.len() * BITS_PER_LONG,
        "bitmap range out of bounds"
    );
    for bit in start..end {
        set_bit(map, bit);
    }
}

pub fn bitmap_clear(map: &mut [u64], start: usize, bits: usize) {
    let end = start.checked_add(bits).expect("bitmap range overflow");
    assert!(
        end <= map.len() * BITS_PER_LONG,
        "bitmap range out of bounds"
    );
    for bit in start..end {
        let word = &mut map[bit / BITS_PER_LONG];
        *word &= !(1u64 << (bit % BITS_PER_LONG));
    }
}

pub fn set_bit(map: &mut [u64], bit: usize) {
    assert!(bit < map.len() * BITS_PER_LONG, "bitmap bit out of bounds");
    map[bit / BITS_PER_LONG] |= 1u64 << (bit % BITS_PER_LONG);
}

pub fn test_bit(map: &[u64], bit: usize) -> bool {
    assert!(bit < map.len() * BITS_PER_LONG, "bitmap bit out of bounds");
    map[bit / BITS_PER_LONG] & (1u64 << (bit % BITS_PER_LONG)) != 0
}

pub fn find_next_bit(map: &[u64], size: usize, start: usize) -> usize {
    assert!(start <= size && size <= map.len() * BITS_PER_LONG);
    for bit in start..size {
        if test_bit(map, bit) {
            return bit;
        }
    }
    size
}

pub fn find_next_zero_bit(map: &[u64], size: usize, start: usize) -> usize {
    assert!(start <= size && size <= map.len() * BITS_PER_LONG);
    for bit in start..size {
        if !test_bit(map, bit) {
            return bit;
        }
    }
    size
}

pub fn find_last_bit(map: &[u64], size: usize) -> usize {
    assert!(size <= map.len() * BITS_PER_LONG);
    for bit in (0..size).rev() {
        if test_bit(map, bit) {
            return bit;
        }
    }
    size
}

fn bitmap_fill(map: &mut [u64], bits: usize) {
    assert!(bits <= map.len() * BITS_PER_LONG);
    bitmap_set(map, 0, bits);
}

const BLOCK_WORDS: usize = PCPU_BITMAP_BLOCK_BITS / BITS_PER_LONG;

pub(crate) fn block_map(map: &[u64], index: usize) -> &[u64] {
    let start = index * BLOCK_WORDS;
    &map[start..start + BLOCK_WORDS]
}

fn region_overlap(a: i32, b: i32, x: i32, y: i32) -> bool {
    a < y && x < b
}

pub(crate) fn update_empty_pages(
    chunk: &mut PcpuChunk,
    nr: i32,
    reserved_chunk: *mut PcpuChunk,
    global_empty_pages: &mut i32,
) {
    chunk.nr_empty_pop_pages += nr;
    if core::ptr::addr_of_mut!(*chunk) != reserved_chunk && !chunk.isolated {
        *global_empty_pages += nr;
    }
}

/// `pcpu_block_refresh_hint` (:774-796), over one page-sized metadata block.
fn block_refresh_hint(block: &mut BlockMd, alloc_map: &[u64]) {
    let start = if block.scan_hint != 0 {
        let start = block.scan_hint_start + block.scan_hint;
        block.contig_hint_start = block.scan_hint_start;
        block.contig_hint = block.scan_hint;
        block.scan_hint = 0;
        start
    } else {
        block.contig_hint = 0;
        block.first_free
    };
    block.right_free = 0;
    let mut cursor = start as usize;
    while cursor < PCPU_BITMAP_BLOCK_BITS {
        let free_start = find_next_zero_bit(alloc_map, PCPU_BITMAP_BLOCK_BITS, cursor);
        if free_start == PCPU_BITMAP_BLOCK_BITS {
            break;
        }
        let free_end = find_next_bit(alloc_map, PCPU_BITMAP_BLOCK_BITS, free_start);
        block.update(free_start as i32, free_end as i32);
        cursor = free_end + 1;
    }
}

/// `pcpu_next_md_free_region` (:365-404).  The metadata, including its
/// deliberately approximate hints, is an input to this iterator.
fn next_md_free_region(blocks: &[BlockMd], bit_off: &mut i32, bits: &mut i32) {
    let mut index = (*bit_off / PCPU_BITMAP_BLOCK_BITS as i32) as usize;
    let mut block_off = *bit_off % PCPU_BITMAP_BLOCK_BITS as i32;
    *bits = 0;
    while index < blocks.len() {
        let block = blocks[index];
        if *bits != 0 {
            *bits += block.left_free;
            if block.left_free == PCPU_BITMAP_BLOCK_BITS as i32 {
                index += 1;
                continue;
            }
            return;
        }

        *bits = block.contig_hint;
        if *bits != 0
            && block.contig_hint_start >= block_off
            && *bits + block.contig_hint_start < PCPU_BITMAP_BLOCK_BITS as i32
        {
            *bit_off = index as i32 * PCPU_BITMAP_BLOCK_BITS as i32 + block.contig_hint_start;
            return;
        }
        block_off = 0;
        *bits = block.right_free;
        *bit_off = (index as i32 + 1) * PCPU_BITMAP_BLOCK_BITS as i32 - block.right_free;
        index += 1;
    }
}

/// `pcpu_chunk_refresh_hint` (:745-764), including the pinned hint promotion
/// and the metadata-driven free-region iteration order.
pub(crate) fn chunk_refresh_hint(chunk: &mut PcpuChunk, blocks: &[BlockMd], full_scan: bool) {
    let map_bits = chunk.nr_pages * PCPU_BITMAP_BLOCK_BITS as i32;
    let mut chunk_md = chunk.chunk_md;
    let mut bit_off = if !full_scan && chunk_md.scan_hint != 0 {
        let bit_off = chunk_md.scan_hint_start + chunk_md.scan_hint;
        chunk_md.contig_hint_start = chunk_md.scan_hint_start;
        chunk_md.contig_hint = chunk_md.scan_hint;
        chunk_md.scan_hint = 0;
        bit_off
    } else {
        chunk_md.contig_hint = 0;
        chunk_md.first_free
    };
    let mut bits = 0;
    next_md_free_region(blocks, &mut bit_off, &mut bits);
    while bit_off < map_bits {
        chunk_md.update(bit_off, bit_off + bits);
        bit_off += bits + 1;
        next_md_free_region(blocks, &mut bit_off, &mut bits);
    }
    chunk.chunk_md = chunk_md;
}

/// `pcpu_block_update_hint_alloc` (:808-943), specialized to the first-chunk
/// hiding operations.  It intentionally preserves the pinned approximate and
/// sometimes stale hint fields rather than recomputing exact free extents.
pub(crate) fn block_update_hint_alloc(
    chunk: &mut PcpuChunk,
    alloc_map: &[u64],
    md_blocks: &mut [BlockMd],
    bit_off: i32,
    bits: i32,
    reserved_chunk: *mut PcpuChunk,
    global_empty_pages: &mut i32,
) {
    assert!(bits > 0, "per-CPU hint allocation must be nonempty");
    let s_index = (bit_off / PCPU_BITMAP_BLOCK_BITS as i32) as usize;
    let e_index = ((bit_off + bits - 1) / PCPU_BITMAP_BLOCK_BITS as i32) as usize;
    let s_off = bit_off % PCPU_BITMAP_BLOCK_BITS as i32;
    let e_off = (bit_off + bits - 1) % PCPU_BITMAP_BLOCK_BITS as i32 + 1;
    let mut s_block = md_blocks[s_index];
    let mut e_block = md_blocks[e_index];
    let mut nr_empty_pages = 0;

    if s_block.contig_hint == PCPU_BITMAP_BLOCK_BITS as i32 {
        nr_empty_pages += 1;
    }
    if s_off == s_block.first_free {
        s_block.first_free = find_next_zero_bit(
            block_map(alloc_map, s_index),
            PCPU_BITMAP_BLOCK_BITS,
            (s_off + bits) as usize,
        ) as i32;
    }
    if region_overlap(
        s_block.scan_hint_start,
        s_block.scan_hint_start + s_block.scan_hint,
        s_off,
        s_off + bits,
    ) {
        s_block.scan_hint = 0;
    }
    if region_overlap(
        s_block.contig_hint_start,
        s_block.contig_hint_start + s_block.contig_hint,
        s_off,
        s_off + bits,
    ) {
        if s_off == 0 {
            s_block.left_free = 0;
        }
        block_refresh_hint(&mut s_block, block_map(alloc_map, s_index));
    } else {
        s_block.left_free = s_block.left_free.min(s_off);
        if s_index == e_index {
            s_block.right_free = s_block
                .right_free
                .min(PCPU_BITMAP_BLOCK_BITS as i32 - e_off);
        } else {
            s_block.right_free = 0;
        }
    }

    if s_index != e_index {
        if e_block.contig_hint == PCPU_BITMAP_BLOCK_BITS as i32 {
            nr_empty_pages += 1;
        }
        e_block.first_free = find_next_zero_bit(
            block_map(alloc_map, e_index),
            PCPU_BITMAP_BLOCK_BITS,
            e_off as usize,
        ) as i32;
        if e_off != PCPU_BITMAP_BLOCK_BITS as i32 {
            if e_off > e_block.scan_hint_start {
                e_block.scan_hint = 0;
            }
            e_block.left_free = 0;
            if e_off > e_block.contig_hint_start {
                block_refresh_hint(&mut e_block, block_map(alloc_map, e_index));
            } else {
                e_block.right_free = e_block
                    .right_free
                    .min(PCPU_BITMAP_BLOCK_BITS as i32 - e_off);
            }
        }
        nr_empty_pages += (e_index - s_index - 1) as i32;
    }

    md_blocks[s_index] = s_block;
    if s_index != e_index {
        md_blocks[e_index] = e_block;
        // When e_off is a full block, C advances e_block before resetting the
        // intermediate blocks; the original end block therefore is reset too.
        let reset_end = if e_off == PCPU_BITMAP_BLOCK_BITS as i32 {
            e_index + 1
        } else {
            e_index
        };
        for block in md_blocks.iter_mut().take(reset_end).skip(s_index + 1) {
            block.scan_hint = 0;
            block.contig_hint = 0;
            block.left_free = 0;
            block.right_free = 0;
        }
    }

    if nr_empty_pages != 0 {
        update_empty_pages(chunk, -nr_empty_pages, reserved_chunk, global_empty_pages);
    }
    if region_overlap(
        chunk.chunk_md.scan_hint_start,
        chunk.chunk_md.scan_hint_start + chunk.chunk_md.scan_hint,
        bit_off,
        bit_off + bits,
    ) {
        chunk.chunk_md.scan_hint = 0;
    }
    if region_overlap(
        chunk.chunk_md.contig_hint_start,
        chunk.chunk_md.contig_hint_start + chunk.chunk_md.contig_hint,
        bit_off,
        bit_off + bits,
    ) {
        chunk_refresh_hint(chunk, md_blocks, false);
    }
}

/// Initialize one allocated first-chunk object and its three auxiliary maps.
///
/// # Safety
///
/// `chunk` must point to `geometry.chunk_size` writable, 64-byte-aligned
/// bytes; `alloc_map`, `bound_map`, and `md_blocks` must point to the exact
/// corresponding writable allocations, with natural alignment and no overlap
/// with one another or with `chunk`.  The caller must keep all four extents
/// alive for every later use.  `global_empty_pages` is the allocator-global
/// counter and must be exclusively borrowed for this early-boot operation.
pub unsafe fn init_first_chunk(
    chunk: *mut PcpuChunk,
    alloc_map: *mut u64,
    bound_map: *mut u64,
    md_blocks: *mut BlockMd,
    geometry: FirstChunkGeometry,
    reserved_chunk: *mut PcpuChunk,
    global_empty_pages: &mut i32,
) -> Result<(), GeometryError> {
    if chunk.is_null()
        || (geometry.alloc_map_words != 0 && alloc_map.is_null())
        || (geometry.bound_map_words != 0 && bound_map.is_null())
        || (geometry.nr_pages != 0 && md_blocks.is_null())
    {
        return Err(GeometryError::Overflow);
    }
    if !(chunk as usize).is_multiple_of(core::mem::align_of::<PcpuChunk>())
        || !(alloc_map as usize).is_multiple_of(core::mem::align_of::<u64>())
        || !(bound_map as usize).is_multiple_of(core::mem::align_of::<u64>())
        || !(md_blocks as usize).is_multiple_of(core::mem::align_of::<BlockMd>())
    {
        return Err(GeometryError::Overflow);
    }

    // memblock_alloc_or_panic zeroes each allocation.  Repeat that contract
    // here rather than depending on the previous contents of RAM.
    core::ptr::write_bytes(chunk.cast::<u8>(), 0, geometry.chunk_size as usize);
    chunk.write(PcpuChunk::zero());
    if geometry.alloc_map_size != 0 {
        core::ptr::write_bytes(alloc_map.cast::<u8>(), 0, geometry.alloc_map_size as usize);
    }
    if geometry.bound_map_size != 0 {
        core::ptr::write_bytes(bound_map.cast::<u8>(), 0, geometry.bound_map_size as usize);
    }
    if geometry.md_blocks_size != 0 {
        core::ptr::write_bytes(md_blocks.cast::<u8>(), 0, geometry.md_blocks_size as usize);
    }

    let (alloc_words, bound_words, populated_words, nr_pages, region_bits) = (
        geometry.alloc_map_words,
        geometry.bound_map_words,
        geometry.populated_words,
        geometry.nr_pages,
        geometry.region_bits,
    );
    let alloc_ptr = if alloc_words == 0 {
        core::ptr::NonNull::<u64>::dangling().as_ptr()
    } else {
        alloc_map
    };
    let bound_ptr = if bound_words == 0 {
        core::ptr::NonNull::<u64>::dangling().as_ptr()
    } else {
        bound_map
    };
    let blocks_ptr = if nr_pages == 0 {
        core::ptr::NonNull::<BlockMd>::dangling().as_ptr()
    } else {
        md_blocks
    };
    let alloc = core::slice::from_raw_parts_mut(alloc_ptr, alloc_words);
    let bound = core::slice::from_raw_parts_mut(bound_ptr, bound_words);
    let blocks = core::slice::from_raw_parts_mut(blocks_ptr, nr_pages);

    // Fill the flexible array in a short raw-pointer scope.  No mutable slice
    // into the chunk allocation remains live while chunk fields are accessed.
    {
        let populated = core::slice::from_raw_parts_mut(
            core::ptr::addr_of_mut!((*chunk).populated).cast::<u64>(),
            populated_words,
        );
        bitmap_fill(populated, nr_pages);
    }

    (*chunk).list.init();
    (*chunk).free_bytes = geometry.map_size as i32;
    (*chunk).chunk_md = BlockMd::new(region_bits as i32);
    (*chunk).bound_map = bound_map as u64;
    (*chunk).base_addr = geometry.aligned_addr;
    (*chunk).alloc_map = alloc_map as u64;
    (*chunk).md_blocks = md_blocks as u64;
    (*chunk).data = 0;
    (*chunk).immutable = true;
    (*chunk).isolated = false;
    (*chunk).start_offset = geometry.start_offset;
    (*chunk).end_offset = geometry.end_offset;
    (*chunk).nr_pages = nr_pages as i32;
    (*chunk).nr_populated = nr_pages as i32;
    (*chunk).nr_empty_pop_pages = nr_pages as i32;
    for block in blocks.iter_mut() {
        *block = BlockMd::new(PCPU_BITMAP_BLOCK_BITS as i32);
    }

    if geometry.start_offset != 0 {
        let offset_bits = geometry.start_offset as usize / PCPU_MIN_ALLOC_SIZE as usize;
        bitmap_set(alloc, 0, offset_bits);
        set_bit(bound, 0);
        set_bit(bound, offset_bits);
        (*chunk).chunk_md.first_free = offset_bits as i32;
        block_update_hint_alloc(
            &mut *chunk,
            alloc,
            blocks,
            0,
            offset_bits as i32,
            reserved_chunk,
            global_empty_pages,
        );
    }
    if geometry.end_offset != 0 {
        let offset_bits = geometry.end_offset as usize / PCPU_MIN_ALLOC_SIZE as usize;
        let start = region_bits - offset_bits;
        bitmap_set(alloc, start, offset_bits);
        set_bit(
            bound,
            (geometry.start_offset as usize + geometry.map_size as usize)
                / PCPU_MIN_ALLOC_SIZE as usize,
        );
        set_bit(bound, region_bits);
        block_update_hint_alloc(
            &mut *chunk,
            alloc,
            blocks,
            start as i32,
            offset_bits as i32,
            reserved_chunk,
            global_empty_pages,
        );
    }
    Ok(())
}
