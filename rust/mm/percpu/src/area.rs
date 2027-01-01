// SPDX-License-Identifier: GPL-2.0-only
//! Dynamic area search and updates over an initialized `pcpu_chunk`.
//!
//! These routines mirror the pinned first-chunk allocator path.  They do not
//! create chunks or populate pages; callers provide an initialized chunk and
//! its live maps.  The raw-pointer interface is confined to this module so
//! the payload can use its memblock-backed storage without weakening the
//! safe bitmap and metadata helpers.

use list::ListHead;

use crate::chunk::{
    bitmap_clear, bitmap_set, bits_to_longs, block_map, block_update_hint_alloc,
    chunk_refresh_hint, chunk_slot, find_last_bit, find_next_bit, find_next_zero_bit, move_chunk,
    relocate_chunk, set_bit, size_to_slot, test_bit, update_empty_pages, BlockMd,
};
use crate::{
    PcpuChunk, PerCpuArea, PAGE_SIZE, PCPU_BITMAP_BLOCK_BITS, PCPU_MIN_ALLOC_SIZE,
    PCPU_MIN_UNIT_SIZE,
};

/// A dynamic-area failure.  `NoSpace` is the allocator's ordinary failed
/// fit; the other variants identify a violated caller or geometry contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaError {
    InvalidRequest,
    NoSpace,
    InvalidFree,
    NewChunkRequired,
    PopulationRequired,
    Geometry,
}

fn map_bits(chunk: &PcpuChunk) -> Result<i32, AreaError> {
    if chunk.nr_pages < 0 {
        return Err(AreaError::Geometry);
    }
    (chunk.nr_pages as i64)
        .checked_mul(PCPU_BITMAP_BLOCK_BITS as i64)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or(AreaError::Geometry)
}

fn align_up(value: i32, align: i32) -> Result<i32, AreaError> {
    if align <= 0 {
        return Err(AreaError::InvalidRequest);
    }
    let value = value as i64;
    let align = align as i64;
    let result = (value + align - 1) & !(align - 1);
    i32::try_from(result).map_err(|_| AreaError::Geometry)
}

fn check_block_hint(block: &BlockMd, alloc_bits: i32, align: i32) -> Result<bool, AreaError> {
    let start = align_up(block.contig_hint_start, align)?;
    Ok(start - block.contig_hint_start + alloc_bits <= block.contig_hint)
}

fn next_hint(block: &BlockMd, alloc_bits: i32) -> i32 {
    if block.scan_hint != 0
        && block.contig_hint_start > block.scan_hint_start
        && alloc_bits > block.scan_hint
    {
        block.scan_hint_start + block.scan_hint
    } else {
        block.first_free
    }
}

/// `pcpu_next_fit_region` over the metadata blocks.
fn next_fit_region(
    blocks: &[BlockMd],
    map_bits: i32,
    alloc_bits: i32,
    align: i32,
    bit_off: &mut i32,
    bits: &mut i32,
) -> Result<(), AreaError> {
    if *bit_off < 0 {
        return Err(AreaError::Geometry);
    }
    let mut index = (*bit_off / PCPU_BITMAP_BLOCK_BITS as i32) as usize;
    let mut block_off = *bit_off % PCPU_BITMAP_BLOCK_BITS as i32;
    *bits = 0;
    while index < blocks.len() {
        let block = blocks[index];
        if *bits != 0 {
            *bits += block.left_free;
            if *bits >= alloc_bits {
                return Ok(());
            }
            if block.left_free == PCPU_BITMAP_BLOCK_BITS as i32 {
                index += 1;
                continue;
            }
        }

        *bits = align_up(block.contig_hint_start, align)? - block.contig_hint_start;
        if block.contig_hint != 0
            && block.contig_hint_start >= block_off
            && block.contig_hint >= *bits + alloc_bits
        {
            let start = next_hint(&block, alloc_bits);
            *bits += alloc_bits + block.contig_hint_start - start;
            *bit_off = index as i32 * PCPU_BITMAP_BLOCK_BITS as i32 + start;
            return Ok(());
        }
        block_off = 0;
        *bit_off = align_up(PCPU_BITMAP_BLOCK_BITS as i32 - block.right_free, align)?;
        *bits = PCPU_BITMAP_BLOCK_BITS as i32 - *bit_off;
        *bit_off += index as i32 * PCPU_BITMAP_BLOCK_BITS as i32;
        if *bits >= alloc_bits {
            return Ok(());
        }
        index += 1;
    }
    *bit_off = map_bits;
    Ok(())
}

pub(crate) fn is_populated(
    populated: &[u64],
    nr_pages: i32,
    bit_off: i32,
    bits: i32,
) -> Result<(bool, i32), AreaError> {
    if nr_pages < 0 || bit_off < 0 || bits <= 0 {
        return Err(AreaError::Geometry);
    }
    let start_bytes = bit_off as i64 * PCPU_MIN_ALLOC_SIZE as i64;
    let end_bytes = (bit_off as i64 + bits as i64) * PCPU_MIN_ALLOC_SIZE as i64;
    let start_page =
        i32::try_from(start_bytes / PAGE_SIZE as i64).map_err(|_| AreaError::Geometry)?;
    let mut end_page =
        i32::try_from(end_bytes / PAGE_SIZE as i64).map_err(|_| AreaError::Geometry)?;
    if end_bytes % PAGE_SIZE as i64 != 0 {
        end_page = end_page.checked_add(1).ok_or(AreaError::Geometry)?;
    }
    if start_page < 0 || end_page > nr_pages || start_page > end_page {
        return Err(AreaError::Geometry);
    }
    let start = find_next_zero_bit(populated, end_page as usize, start_page as usize);
    if start >= end_page as usize {
        return Ok((true, bit_off));
    }
    let end = find_next_bit(populated, end_page as usize, start + 1);
    let next_off = end as i32 * (PAGE_SIZE / PCPU_MIN_ALLOC_SIZE) as i32;
    Ok((false, next_off))
}

/// Check whether the requested byte range is populated in every unit's
/// populated bitmap.  The chunk and trailing bitmap must be live.
///
/// # Safety
/// `chunk` and its trailing populated bitmap must remain live and readable for
/// the complete call.
pub unsafe fn area_is_populated(
    chunk: *mut PcpuChunk,
    off: i32,
    size: u64,
) -> Result<bool, AreaError> {
    if off < 0
        || off % PCPU_MIN_ALLOC_SIZE as i32 != 0
        || size == 0
        || !size.is_multiple_of(PCPU_MIN_ALLOC_SIZE)
    {
        return Err(AreaError::InvalidRequest);
    }
    let chunk_ref = unsafe { &*chunk };
    let nr_pages = chunk_ref.nr_pages;
    if nr_pages <= 0 {
        return Err(AreaError::Geometry);
    }
    let populated = unsafe {
        core::slice::from_raw_parts(
            core::ptr::addr_of!(chunk_ref.populated) as *const u64,
            bits_to_longs(nr_pages as u64) as usize,
        )
    };
    let bits = i32::try_from(size / PCPU_MIN_ALLOC_SIZE).map_err(|_| AreaError::Geometry)?;
    let (populated_fit, _) =
        is_populated(populated, nr_pages, off / PCPU_MIN_ALLOC_SIZE as i32, bits)?;
    Ok(populated_fit)
}

/// `pcpu_find_block_fit`: find a metadata-guided starting bit for an area.
///
/// # Safety
/// `chunk` and all of its maps must be live and read-only for this call.
pub unsafe fn find_block_fit(
    chunk: *mut PcpuChunk,
    alloc_bits: i32,
    align_bytes: u64,
    pop_only: bool,
) -> Result<i32, AreaError> {
    if alloc_bits <= 0
        || !(PCPU_MIN_ALLOC_SIZE..=PAGE_SIZE).contains(&align_bytes)
        || !align_bytes.is_power_of_two()
    {
        return Err(AreaError::InvalidRequest);
    }
    let chunk_ref = unsafe { &*chunk };
    let map_bits = map_bits(chunk_ref)?;
    if map_bits == 0 {
        return Err(AreaError::NoSpace);
    }
    let align = (align_bytes / PCPU_MIN_ALLOC_SIZE) as i32;
    if !check_block_hint(&chunk_ref.chunk_md, alloc_bits, align)? {
        return Err(AreaError::NoSpace);
    }
    let blocks = unsafe {
        core::slice::from_raw_parts(
            chunk_ref.md_blocks as *const BlockMd,
            chunk_ref.nr_pages as usize,
        )
    };
    let populated = if chunk_ref.nr_pages == 0 {
        &[][..]
    } else {
        unsafe {
            core::slice::from_raw_parts(
                core::ptr::addr_of!(chunk_ref.populated) as *const u64,
                bits_to_longs(chunk_ref.nr_pages as u64) as usize,
            )
        }
    };
    let mut bit_off = next_hint(&chunk_ref.chunk_md, alloc_bits);
    let mut bits = 0;
    next_fit_region(blocks, map_bits, alloc_bits, align, &mut bit_off, &mut bits)?;
    while bit_off < map_bits {
        if bit_off < 0 {
            return Err(AreaError::Geometry);
        }
        if !pop_only {
            return Ok(bit_off);
        }
        let (populated_fit, next_off) = is_populated(populated, chunk_ref.nr_pages, bit_off, bits)?;
        if populated_fit {
            return Ok(bit_off);
        }
        bit_off = next_off;
        bits = 0;
        next_fit_region(blocks, map_bits, alloc_bits, align, &mut bit_off, &mut bits)?;
    }
    Err(AreaError::NoSpace)
}

/// Modified `bitmap_find_next_zero_area_off` used by `pcpu_alloc_area`.
fn find_zero_area(
    map: &[u64],
    size: i32,
    start: i32,
    nr: i32,
    align_mask: u32,
    largest_off: &mut usize,
    largest_bits: &mut usize,
) -> Result<i32, AreaError> {
    if size < 0 || start < 0 || nr <= 0 || start > size {
        return Err(AreaError::InvalidRequest);
    }
    let size = size as usize;
    let nr = nr as usize;
    let mut start = start as usize;
    let align_mask = align_mask as usize;
    loop {
        let mut index = find_next_zero_bit(map, size, start);
        index = index
            .checked_add(align_mask)
            .map(|value| value & !align_mask)
            .ok_or(AreaError::Geometry)?;
        let area_off = index;
        let end = index.checked_add(nr).ok_or(AreaError::Geometry)?;
        if end > size {
            return i32::try_from(end).map_err(|_| AreaError::Geometry);
        }
        let next = find_next_bit(map, end, index);
        if next < end {
            let area_bits = next - area_off;
            if area_bits > *largest_bits
                || (area_bits == *largest_bits
                    && *largest_off != 0
                    && (area_off == 0
                        || area_off.trailing_zeros() > (*largest_off).trailing_zeros()))
            {
                *largest_off = area_off;
                *largest_bits = area_bits;
            }
            start = next + 1;
            continue;
        }
        return i32::try_from(index).map_err(|_| AreaError::Geometry);
    }
}

/// `pcpu_block_update_scan` for a scanned alignment hole.
fn block_update_scan(blocks: &mut [BlockMd], alloc: &[u64], bit_off: i32, bits: i32) {
    let s_off = bit_off % PCPU_BITMAP_BLOCK_BITS as i32;
    let e_off = s_off + bits;
    if e_off > PCPU_BITMAP_BLOCK_BITS as i32 {
        return;
    }
    let index = (bit_off / PCPU_BITMAP_BLOCK_BITS as i32) as usize;
    let last = find_last_bit(block_map(alloc, index), s_off as usize) as i32;
    let start = if s_off == last { 0 } else { last + 1 };
    blocks[index].update(start, e_off);
}

/// Allocate an area from an initialized chunk and publish its map/hint state.
///
/// # Safety
/// The chunk, its allocation/boundary/metadata maps, slot list, and reserved
/// chunk must be live, aligned, disjoint where required, and exclusively
/// owned by this early-boot caller.  `global_empty_pages` is the allocator's
/// single global counter.
#[allow(clippy::too_many_arguments)]
pub unsafe fn alloc_area(
    chunk: *mut PcpuChunk,
    alloc_bits: i32,
    align_bytes: u64,
    start: i32,
    unit_size: u64,
    free_slot: u32,
    lists: *mut ListHead,
    nr_slots: u32,
    reserved_chunk: *mut PcpuChunk,
    global_empty_pages: &mut i32,
) -> Result<i32, AreaError> {
    unsafe {
        alloc_area_impl(
            chunk,
            alloc_bits,
            align_bytes,
            start,
            unit_size,
            free_slot,
            lists,
            nr_slots,
            reserved_chunk,
            global_empty_pages,
            false,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn alloc_area_impl(
    chunk: *mut PcpuChunk,
    alloc_bits: i32,
    align_bytes: u64,
    start: i32,
    unit_size: u64,
    free_slot: u32,
    lists: *mut ListHead,
    nr_slots: u32,
    reserved_chunk: *mut PcpuChunk,
    global_empty_pages: &mut i32,
    require_populated: bool,
) -> Result<i32, AreaError> {
    if alloc_bits <= 0
        || !(PCPU_MIN_ALLOC_SIZE..=PAGE_SIZE).contains(&align_bytes)
        || !align_bytes.is_power_of_two()
        || start < 0
    {
        return Err(AreaError::InvalidRequest);
    }
    let chunk_ref = unsafe { &*chunk };
    let map_bits = map_bits(chunk_ref)?;
    if map_bits == 0 {
        return Err(AreaError::NoSpace);
    }
    let align_mask = (align_bytes / PCPU_MIN_ALLOC_SIZE - 1) as u32;
    let end = (start as i64 + alloc_bits as i64 + PCPU_BITMAP_BLOCK_BITS as i64)
        .min(map_bits as i64) as i32;
    let alloc = unsafe {
        core::slice::from_raw_parts(
            chunk_ref.alloc_map as *const u64,
            bits_to_longs(map_bits as u64) as usize,
        )
    };
    let mut largest_off = 0;
    let mut largest_bits = 0;
    let bit_off = find_zero_area(
        alloc,
        end,
        start,
        alloc_bits,
        align_mask,
        &mut largest_off,
        &mut largest_bits,
    )?;
    if bit_off >= end {
        return Err(AreaError::NoSpace);
    }
    if require_populated {
        let off = bit_off
            .checked_mul(PCPU_MIN_ALLOC_SIZE as i32)
            .ok_or(AreaError::Geometry)?;
        let size = (alloc_bits as u64) * PCPU_MIN_ALLOC_SIZE;
        if !unsafe { area_is_populated(chunk, off, size) }? {
            return Err(AreaError::PopulationRequired);
        }
    }
    // `find_zero_area` returns the largest skipped region in these outputs;
    // the pinned scan update uses that region to recover alignment holes.
    let area_off = largest_off as i32;
    let area_bits = largest_bits as i32;
    let oslot = chunk_slot(chunk_ref, unit_size, free_slot) as i32;
    let new_free = (chunk_ref.free_bytes as i64)
        .checked_sub(alloc_bits as i64 * PCPU_MIN_ALLOC_SIZE as i64)
        .ok_or(AreaError::Geometry)?;
    if new_free < 0 || new_free > i32::MAX as i64 {
        return Err(AreaError::Geometry);
    }

    let chunk_mut = unsafe { &mut *chunk };
    let alloc_ptr = chunk_mut.alloc_map;
    let bound_ptr = chunk_mut.bound_map;
    let md_ptr = chunk_mut.md_blocks;
    let alloc = unsafe {
        core::slice::from_raw_parts_mut(
            alloc_ptr as *mut u64,
            bits_to_longs(map_bits as u64) as usize,
        )
    };
    let bound = unsafe {
        core::slice::from_raw_parts_mut(
            bound_ptr as *mut u64,
            bits_to_longs(map_bits as u64 + 1) as usize,
        )
    };
    let blocks = unsafe {
        core::slice::from_raw_parts_mut(md_ptr as *mut BlockMd, chunk_mut.nr_pages as usize)
    };
    if area_bits != 0 {
        block_update_scan(blocks, alloc, area_off, area_bits);
    }
    bitmap_set(alloc, bit_off as usize, alloc_bits as usize);
    set_bit(bound, bit_off as usize);
    bitmap_clear(bound, bit_off as usize + 1, alloc_bits as usize - 1);
    set_bit(bound, bit_off as usize + alloc_bits as usize);
    chunk_mut.free_bytes = new_free as i32;
    if bit_off == chunk_mut.chunk_md.first_free {
        chunk_mut.chunk_md.first_free = find_next_zero_bit(
            alloc,
            map_bits as usize,
            bit_off as usize + alloc_bits as usize,
        ) as i32;
    }
    block_update_hint_alloc(
        chunk_mut,
        alloc,
        blocks,
        bit_off,
        alloc_bits,
        reserved_chunk,
        global_empty_pages,
    );
    relocate_chunk(
        chunk,
        lists,
        nr_slots,
        unit_size,
        free_slot,
        reserved_chunk,
        oslot,
    );
    bit_off
        .checked_mul(PCPU_MIN_ALLOC_SIZE as i32)
        .ok_or(AreaError::Geometry)
}

/// `pcpu_block_update_hint_free` over the live maps.
fn block_update_hint_free(
    chunk: &mut PcpuChunk,
    alloc: &[u64],
    blocks: &mut [BlockMd],
    bit_off: i32,
    bits: i32,
    reserved_chunk: *mut PcpuChunk,
    global_empty_pages: &mut i32,
) {
    let s_index = (bit_off / PCPU_BITMAP_BLOCK_BITS as i32) as usize;
    let e_index = ((bit_off + bits - 1) / PCPU_BITMAP_BLOCK_BITS as i32) as usize;
    let s_off = bit_off % PCPU_BITMAP_BLOCK_BITS as i32;
    let e_off = (bit_off + bits - 1) % PCPU_BITMAP_BLOCK_BITS as i32 + 1;
    let s_block = blocks[s_index];
    let e_block = blocks[e_index];
    let mut start = s_off;
    if s_off == s_block.contig_hint + s_block.contig_hint_start {
        start = s_block.contig_hint_start;
    } else {
        let last = find_last_bit(block_map(alloc, s_index), start as usize) as i32;
        start = if start == last { 0 } else { last + 1 };
    }
    let mut end = e_off;
    if e_off == e_block.contig_hint_start {
        end = e_block.contig_hint_start + e_block.contig_hint;
    } else {
        end = find_next_bit(
            block_map(alloc, e_index),
            PCPU_BITMAP_BLOCK_BITS,
            end as usize,
        ) as i32;
    }
    let end_for_start = if s_index == e_index {
        end
    } else {
        PCPU_BITMAP_BLOCK_BITS as i32
    };
    let mut nr_empty_pages = 0;
    if start == 0 && end_for_start == PCPU_BITMAP_BLOCK_BITS as i32 {
        nr_empty_pages += 1;
    }
    blocks[s_index].update(start, end_for_start);
    if s_index != e_index {
        if end == PCPU_BITMAP_BLOCK_BITS as i32 {
            nr_empty_pages += 1;
        }
        blocks[e_index].update(0, end);
        nr_empty_pages += (e_index - s_index - 1) as i32;
        for block in blocks.iter_mut().take(e_index).skip(s_index + 1) {
            block.first_free = 0;
            block.scan_hint = 0;
            block.contig_hint_start = 0;
            block.contig_hint = PCPU_BITMAP_BLOCK_BITS as i32;
            block.left_free = PCPU_BITMAP_BLOCK_BITS as i32;
            block.right_free = PCPU_BITMAP_BLOCK_BITS as i32;
        }
    }
    if nr_empty_pages != 0 {
        update_empty_pages(chunk, nr_empty_pages, reserved_chunk, global_empty_pages);
    }
    if end - start >= PCPU_BITMAP_BLOCK_BITS as i32 || s_index != e_index {
        chunk_refresh_hint(chunk, blocks, true);
    } else {
        chunk
            .chunk_md
            .update(s_index as i32 * PCPU_BITMAP_BLOCK_BITS as i32 + start, end);
    }
}

/// Free an area and restore its allocation map and metadata.
///
/// # Safety
/// The same live-object and exclusive-owner contract as [`alloc_area`]
/// applies.  An invalid free returns `Ok(0)`, matching the pinned no-op
/// result; the caller must treat that as an invalid-free warning.
#[allow(clippy::too_many_arguments)]
pub unsafe fn free_area(
    chunk: *mut PcpuChunk,
    off: i32,
    unit_size: u64,
    free_slot: u32,
    lists: *mut ListHead,
    nr_slots: u32,
    reserved_chunk: *mut PcpuChunk,
    global_empty_pages: &mut i32,
) -> Result<i32, AreaError> {
    if off < 0 || off % PCPU_MIN_ALLOC_SIZE as i32 != 0 {
        return Ok(0);
    }
    let chunk_ref = unsafe { &*chunk };
    let map_bits = map_bits(chunk_ref)?;
    if map_bits == 0 {
        return Ok(0);
    }
    let bit_off = off / PCPU_MIN_ALLOC_SIZE as i32;
    if bit_off >= map_bits {
        return Ok(0);
    }
    let alloc = unsafe {
        core::slice::from_raw_parts(
            chunk_ref.alloc_map as *const u64,
            bits_to_longs(map_bits as u64) as usize,
        )
    };
    let bound = unsafe {
        core::slice::from_raw_parts(
            chunk_ref.bound_map as *const u64,
            bits_to_longs(map_bits as u64 + 1) as usize,
        )
    };
    if !test_bit(alloc, bit_off as usize) || !test_bit(bound, bit_off as usize) {
        return Ok(0);
    }
    let end = find_next_bit(bound, map_bits as usize, bit_off as usize + 1) as i32;
    let bits = end - bit_off;
    if bits <= 0 {
        return Ok(0);
    }
    let freed = bits as i64 * PCPU_MIN_ALLOC_SIZE as i64;
    let new_free = chunk_ref.free_bytes as i64 + freed;
    if new_free > i32::MAX as i64 {
        return Err(AreaError::Geometry);
    }
    let oslot = chunk_slot(chunk_ref, unit_size, free_slot) as i32;

    let chunk_mut = unsafe { &mut *chunk };
    let alloc_ptr = chunk_mut.alloc_map;
    let md_ptr = chunk_mut.md_blocks;
    let alloc = unsafe {
        core::slice::from_raw_parts_mut(
            alloc_ptr as *mut u64,
            bits_to_longs(map_bits as u64) as usize,
        )
    };
    let blocks = unsafe {
        core::slice::from_raw_parts_mut(md_ptr as *mut BlockMd, chunk_mut.nr_pages as usize)
    };
    bitmap_clear(alloc, bit_off as usize, bits as usize);
    chunk_mut.free_bytes = new_free as i32;
    chunk_mut.chunk_md.first_free = chunk_mut.chunk_md.first_free.min(bit_off);
    block_update_hint_free(
        chunk_mut,
        alloc,
        blocks,
        bit_off,
        bits,
        reserved_chunk,
        global_empty_pages,
    );
    relocate_chunk(
        chunk,
        lists,
        nr_slots,
        unit_size,
        free_slot,
        reserved_chunk,
        oslot,
    );
    Ok(freed as i32)
}

/// A borrower for the payload's initialized first/reserved chunks and their
/// slot lists.  The chunks remain owned by the caller; this value only
/// serializes dynamic area operations over them.
pub struct DynamicChunk {
    chunk: *mut PcpuChunk,
    reserved_chunk: *mut PcpuChunk,
    lists: *mut ListHead,
    nr_slots: u32,
    free_slot: u32,
    unit_size: u64,
    unit_offsets: u64,
    unit_stride: u64,
    nr_cpus: u32,
    pcpu_base_addr: u64,
    per_cpu_start: u64,
    global_empty_pages: *mut i32,
}

impl DynamicChunk {
    /// Construct a borrower over live allocator objects.
    ///
    /// # Safety
    /// Every pointer and table must remain live for all subsequent calls;
    /// the caller serializes access and owns the global empty-page counter.
    #[allow(clippy::too_many_arguments)]
    pub const unsafe fn new(
        chunk: *mut PcpuChunk,
        reserved_chunk: *mut PcpuChunk,
        lists: *mut ListHead,
        nr_slots: u32,
        free_slot: u32,
        unit_size: u64,
        unit_offsets: u64,
        unit_stride: u64,
        nr_cpus: u32,
        pcpu_base_addr: u64,
        per_cpu_start: u64,
        global_empty_pages: *mut i32,
    ) -> Self {
        Self {
            chunk,
            reserved_chunk,
            lists,
            nr_slots,
            free_slot,
            unit_size,
            unit_offsets,
            unit_stride,
            nr_cpus,
            pcpu_base_addr,
            per_cpu_start,
            global_empty_pages,
        }
    }

    fn no_space(&self, pop_only: bool) -> Result<Option<PerCpuArea>, AreaError> {
        if pop_only {
            Ok(None)
        } else {
            // The pinned blocking path would create and populate a new chunk.
            // That operation is deliberately not faked in this slice.
            Err(AreaError::NewChunkRequired)
        }
    }

    unsafe fn reintegrate(&mut self, chunk: *mut PcpuChunk) -> Result<(), AreaError> {
        if self.global_empty_pages.is_null() {
            return Err(AreaError::Geometry);
        }
        if unsafe { (*chunk).isolated } {
            unsafe { (*chunk).isolated = false };
            unsafe { *self.global_empty_pages += (*chunk).nr_empty_pop_pages };
            relocate_chunk(
                chunk,
                self.lists,
                self.nr_slots,
                self.unit_size,
                self.free_slot,
                self.reserved_chunk,
                -1,
            );
        }
        Ok(())
    }

    unsafe fn make_area(
        &self,
        chunk: *mut PcpuChunk,
        off: i32,
        size: u64,
    ) -> Result<PerCpuArea, AreaError> {
        if off < 0 || self.nr_cpus == 0 || self.nr_cpus > 64 {
            return Err(AreaError::Geometry);
        }
        let chunk_ref = unsafe { &*chunk };
        if chunk_ref.nr_pages <= 0
            || chunk_ref.start_offset < 0
            || chunk_ref.end_offset < 0
            || chunk_ref.base_addr == 0
        {
            return Err(AreaError::Geometry);
        }
        let region = chunk_ref.nr_pages as u64 * PAGE_SIZE;
        if chunk_ref.start_offset as u64 > region
            || chunk_ref.end_offset as u64 > region
            || (self.unit_offsets == 0 && self.nr_cpus > 1 && self.unit_stride == 0)
        {
            return Err(AreaError::Geometry);
        }
        let end = region - chunk_ref.end_offset as u64;
        let off64 = off as u64;
        let allocation_end = off64.checked_add(size).ok_or(AreaError::Geometry)?;
        if off64 < chunk_ref.start_offset as u64 || allocation_end > end {
            return Err(AreaError::Geometry);
        }
        let mapped_base = chunk_ref
            .base_addr
            .checked_add(off64)
            .ok_or(AreaError::Geometry)?;
        let token = mapped_base
            .wrapping_sub(self.pcpu_base_addr)
            .wrapping_add(self.per_cpu_start);
        // SAFETY: the borrower contract keeps the chunk and unit-offset table
        // alive, and the extent check above covers every possible CPU.
        Ok(unsafe {
            PerCpuArea::new(
                token,
                mapped_base,
                self.unit_offsets,
                self.unit_stride,
                self.nr_cpus,
                size,
                chunk as u64,
                off,
            )
        })
    }

    unsafe fn zero_area(&self, area: &PerCpuArea) -> Result<(), AreaError> {
        if area.size() == 0
            || area.size() > usize::MAX as u64
            || area.nr_cpus() == 0
            || area.nr_cpus() > 64
        {
            return Err(AreaError::Geometry);
        }
        let mut addresses = [0u64; 64];
        for cpu in 0..area.nr_cpus() {
            let address = area.cpu_addr(cpu).map_err(|_| AreaError::Geometry)?;
            address
                .checked_add(area.size())
                .ok_or(AreaError::Geometry)?;
            addresses[cpu as usize] = address;
        }
        // All addresses are validated before the first write, so an addressing
        // failure cannot leave a partially zeroed allocation.
        for address in addresses.into_iter().take(area.nr_cpus() as usize) {
            unsafe { core::ptr::write_bytes(address as *mut u8, 0, area.size() as usize) };
        }
        Ok(())
    }

    unsafe fn rollback_area(&mut self, chunk: *mut PcpuChunk, off: i32) -> Result<(), AreaError> {
        let freed = unsafe {
            free_area(
                chunk,
                off,
                self.unit_size,
                self.free_slot,
                self.lists,
                self.nr_slots,
                self.reserved_chunk,
                &mut *self.global_empty_pages,
            )
        }?;
        if freed == 0 {
            Err(AreaError::InvalidFree)
        } else {
            Ok(())
        }
    }

    unsafe fn alloc_from_chunk(
        &mut self,
        chunk: *mut PcpuChunk,
        size: u64,
        align: u64,
        bits: i32,
        pop_only: bool,
        fit_miss: &mut bool,
    ) -> Result<Option<PerCpuArea>, AreaError> {
        *fit_miss = false;
        let start = match unsafe { find_block_fit(chunk, bits, align, pop_only) } {
            Ok(start) => start,
            Err(AreaError::NoSpace) => {
                *fit_miss = true;
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let off = match unsafe {
            alloc_area_impl(
                chunk,
                bits,
                align,
                start,
                self.unit_size,
                self.free_slot,
                self.lists,
                self.nr_slots,
                self.reserved_chunk,
                &mut *self.global_empty_pages,
                !pop_only,
            )
        } {
            Ok(off) => off,
            Err(AreaError::NoSpace) => return Ok(None),
            Err(error) => return Err(error),
        };
        let result = (|| {
            let area = self.make_area(chunk, off, size)?;
            // The reserved path jumps directly to area_found. Normal
            // chunks rejoin the lists before clearing the CPU copies.
            if chunk != self.reserved_chunk {
                self.reintegrate(chunk)?;
            }
            self.zero_area(&area)?;
            Ok(area)
        })();
        match result {
            Ok(area) => Ok(Some(area)),
            Err(error) => {
                if let Err(cleanup) = self.rollback_area(chunk, off) {
                    panic!("per-CPU rollback failed after {error:?} with {cleanup:?}");
                }
                Err(error)
            }
        }
    }

    /// Allocate and zero one dynamic per-CPU object using the pinned request
    /// validation and first-chunk slot search.
    ///
    /// # Safety
    /// All chunk, map, slot-list, offset-table, and global-counter objects must
    /// remain live and exclusively owned by the serialized caller. Each
    /// unit must supply disjoint writable storage for every allocated
    /// extent. The unit mappings and offset table remain stable through
    /// release, including while the returned descriptor is attached.
    pub unsafe fn alloc(
        &mut self,
        size: u64,
        align: u64,
        reserved: bool,
        gfp: u32,
    ) -> Result<Option<PerCpuArea>, AreaError> {
        let align = align.max(PCPU_MIN_ALLOC_SIZE);
        let size = size
            .checked_add(PCPU_MIN_ALLOC_SIZE - 1)
            .map(|value| value / PCPU_MIN_ALLOC_SIZE * PCPU_MIN_ALLOC_SIZE)
            .ok_or(AreaError::InvalidRequest)?;
        if size == 0
            || size > PCPU_MIN_UNIT_SIZE
            || align > PAGE_SIZE
            || !align.is_power_of_two()
            || self.lists.is_null()
            || self.global_empty_pages.is_null()
        {
            return Err(AreaError::InvalidRequest);
        }
        let bits = (size / PCPU_MIN_ALLOC_SIZE) as i32;
        if bits <= 0 {
            return Err(AreaError::InvalidRequest);
        }
        // gfpflags_allow_blocking tests __GFP_DIRECT_RECLAIM (bit 10).
        let pop_only = gfp & (1 << 10) == 0;
        if reserved && !self.reserved_chunk.is_null() {
            let mut fit_miss = false;
            return unsafe {
                self.alloc_from_chunk(
                    self.reserved_chunk,
                    size,
                    align,
                    bits,
                    pop_only,
                    &mut fit_miss,
                )
            };
        }
        let first_slot = if size == self.unit_size {
            self.free_slot as i32
        } else {
            size_to_slot(size) as i32
        };
        if first_slot > self.free_slot as i32 {
            return self.no_space(pop_only);
        }
        for slot in first_slot..=self.free_slot as i32 {
            let head = unsafe { self.lists.add(slot as usize) };
            let mut entry = unsafe { (*head).next };
            while entry != head as u64 {
                let chunk = entry as *mut PcpuChunk;
                let next = unsafe { (*(entry as *mut ListHead)).next };
                let mut fit_miss = false;
                match unsafe {
                    self.alloc_from_chunk(chunk, size, align, bits, pop_only, &mut fit_miss)
                }? {
                    Some(area) => return Ok(Some(area)),
                    None if fit_miss && slot < 3 => unsafe {
                        move_chunk(
                            chunk,
                            self.lists,
                            self.nr_slots,
                            0,
                            self.reserved_chunk,
                            true,
                        )
                    },
                    None => {}
                }
                entry = next;
            }
        }
        self.no_space(pop_only)
    }

    /// Release a dynamic area through its originating chunk.  The caller
    /// retains the descriptor on error and drops it after success.
    ///
    /// # Safety
    /// The chunk, maps, slot list, offset table, and global counter must remain
    /// live and exclusively owned by the serialized caller.
    pub unsafe fn free(&mut self, area: &PerCpuArea) -> Result<(), AreaError> {
        if self.global_empty_pages.is_null() || self.lists.is_null() {
            return Err(AreaError::Geometry);
        }
        let chunk = area.chunk() as *mut PcpuChunk;
        if chunk != self.chunk && chunk != self.reserved_chunk {
            return Err(AreaError::InvalidFree);
        }
        let freed = unsafe {
            free_area(
                chunk,
                area.off(),
                self.unit_size,
                self.free_slot,
                self.lists,
                self.nr_slots,
                self.reserved_chunk,
                &mut *self.global_empty_pages,
            )
        }?;
        if freed == 0 {
            Err(AreaError::InvalidFree)
        } else {
            Ok(())
        }
    }
}
