// SPDX-License-Identifier: GPL-2.0-only
#![no_std]

//! The ID allocator (`lib/idr.c`'s `ida` subset) over an XArray.
//!
//! The pinned representation is deliberately not a flat bitmap.  The first
//! 63 IDs in each XArray index are value entries; larger populations use a
//! 128-byte, 1,024-bit `ida_bitmap`.  XArray nodes own their RCU heads, while
//! an IDA bitmap itself is released synchronously by `ida_free`/`ida_destroy`.
//! The bitmap cache below is the model's slab pool: exhaustion is reported as
//! `-ENOMEM`, never as a silently truncated ID space.

use core::cell::UnsafeCell;

use rcu::slot::{Guard, Slot};
use xarray::{xa_is_node, xa_is_value, xa_mk_value, xa_to_value, XArray, XaState, GFP_KERNEL};

pub const IDA_BITMAP_LONGS: usize = 16;
pub const IDA_BITMAP_BITS: u32 = 1024;
pub const BITS_PER_XA_VALUE: u32 = 63;
pub const IDA_MAX_ID: u64 = i32::MAX as u64;
pub const IDA_INIT_FLAGS: u32 = 1 | xarray::XA_FLAGS_TRACK_FREE | xarray::xa_flags_mark(0);

const ENOENT: i32 = -2;
const ENOMEM: i32 = -12;
const ENOSPC: i32 = -28;
const EINVAL: i32 = -22;

/// `struct ida_bitmap` (include/linux/idr.h:259-261): sixteen 64-bit words.
#[repr(C)]
pub struct IdaBitmap {
    pub bitmap: [u64; IDA_BITMAP_LONGS],
}

impl IdaBitmap {
    pub const fn new() -> Self {
        Self {
            bitmap: [0; IDA_BITMAP_LONGS],
        }
    }

    fn full(&self) -> bool {
        self.bitmap.iter().all(|word| *word == u64::MAX)
    }

    fn empty(&self) -> bool {
        self.bitmap.iter().all(|word| *word == 0)
    }
}

impl Default for IdaBitmap {
    fn default() -> Self {
        Self::new()
    }
}

// The bitmap pool is the model's `kzalloc_obj(*bitmap, GFP_NOWAIT)` storage.
// It is separate from the XArray node cache: IDA bitmaps are not RCU heads.
const IDA_BITMAP_CAP: usize = 128;
#[repr(transparent)]
struct BitmapSlot(UnsafeCell<IdaBitmap>);

// SAFETY: the cache's free stack serializes every object access, and a slot is
// only dereferenced while its allocation is owned by the caller.
unsafe impl Sync for BitmapSlot {}
static IDA_BITMAP_POOL: [BitmapSlot; IDA_BITMAP_CAP] =
    [const { BitmapSlot(UnsafeCell::new(IdaBitmap::new())) }; IDA_BITMAP_CAP];

pub struct IdaBitmapCache {
    pub cap: usize,
    free: [usize; IDA_BITMAP_CAP],
    nfree: usize,
    pub fail_next: i32,
    pub n_alloc: u64,
    pub n_free: u64,
    pub n_fail: u64,
}

impl IdaBitmapCache {
    const fn new() -> Self {
        let mut free = [0; IDA_BITMAP_CAP];
        let mut i = 0;
        while i < IDA_BITMAP_CAP {
            free[i] = IDA_BITMAP_CAP - 1 - i;
            i += 1;
        }
        Self {
            // Production starts with the complete model pool.  Tests may
            // rebuild a smaller serialized scenario explicitly.
            cap: IDA_BITMAP_CAP,
            free,
            nfree: IDA_BITMAP_CAP,
            fail_next: 0,
            n_alloc: 0,
            n_free: 0,
            n_fail: 0,
        }
    }

    /// Reset the pool for a serialized fresh scenario.  No bitmap or XArray
    /// entry may still refer to the previous pool contents.
    ///
    /// # Safety
    /// The caller must have abandoned every live IDA and callback.
    pub unsafe fn rebuild(&mut self, cap: usize) {
        let cap = cap.min(IDA_BITMAP_CAP);
        for slot in IDA_BITMAP_POOL.iter() {
            unsafe { *slot.0.get() = IdaBitmap::new() };
        }
        self.cap = cap;
        self.nfree = cap;
        for i in 0..cap {
            self.free[i] = cap - 1 - i;
        }
        self.fail_next = 0;
        self.n_alloc = 0;
        self.n_free = 0;
        self.n_fail = 0;
    }

    fn alloc(&mut self) -> u64 {
        if self.fail_next > 0 {
            self.fail_next -= 1;
            self.n_fail += 1;
            return 0;
        }
        if self.nfree == 0 {
            self.n_fail += 1;
            return 0;
        }
        self.nfree -= 1;
        self.n_alloc += 1;
        let id = self.free[self.nfree];
        let bitmap = unsafe { &mut *IDA_BITMAP_POOL[id].0.get() };
        *bitmap = IdaBitmap::new();
        core::ptr::from_mut(bitmap) as u64
    }

    fn free(&mut self, address: u64) {
        let id = self.id_of(address).expect("free of a foreign IDA bitmap");
        assert!(self.nfree < self.cap, "IDA bitmap free-stack overflow");
        self.free[self.nfree] = id;
        self.nfree += 1;
        self.n_free += 1;
        unsafe { *IDA_BITMAP_POOL[id].0.get() = IdaBitmap::new() };
    }

    pub fn free_count(&self) -> usize {
        self.nfree
    }

    pub fn id_of(&self, address: u64) -> Option<usize> {
        if address == 0 || self.cap == 0 {
            return None;
        }
        let base = Self::address_of(0) as u64;
        let stride = core::mem::size_of::<IdaBitmap>() as u64;
        if address < base {
            return None;
        }
        let offset = address - base;
        if !offset.is_multiple_of(stride) {
            return None;
        }
        let id = (offset / stride) as usize;
        (id < self.cap).then_some(id)
    }

    fn address_of(id: usize) -> *mut IdaBitmap {
        IDA_BITMAP_POOL[id].0.get()
    }
}

static IDA_BITMAP_CACHE: Slot<IdaBitmapCache> = Slot::new(IdaBitmapCache::new());

pub fn bitmap_cache() -> Guard<IdaBitmapCache> {
    IDA_BITMAP_CACHE.borrow()
}

struct NeedBitmap;

fn take_bitmap(spare: &mut Option<u64>) -> Result<u64, NeedBitmap> {
    let bitmap = spare.take().unwrap_or_else(|| bitmap_cache().alloc());
    if bitmap == 0 {
        Err(NeedBitmap)
    } else {
        Ok(bitmap)
    }
}

/// The XArray-backed ID allocator (`struct ida`).
/// Only IDA may publish entries. Exposing even a shared XArray would
/// allow safe callers to overwrite its atomic head with a non-bitmap.
///
/// ```compile_fail,E0616
/// let ida = idr::Ida::new();
/// let _ = &ida.xa;
/// ```
pub struct Ida {
    xa: XArray,
    warnings: u64,
}

impl Default for Ida {
    fn default() -> Self {
        Self::new()
    }
}

impl Ida {
    /// `IDA_INIT`: `XA_FLAGS_LOCK_IRQ | XA_FLAGS_ALLOC`.
    pub const fn new() -> Self {
        Self {
            xa: XArray::new_flags(IDA_INIT_FLAGS),
            warnings: 0,
        }
    }

    /// Read-only snapshots of the tree representation.
    pub fn flags(&self) -> u32 {
        self.xa.xa_flags.load(core::sync::atomic::Ordering::Relaxed)
    }

    pub fn head(&self) -> u64 {
        self.xa.xa_head.load(core::sync::atomic::Ordering::Relaxed)
    }

    pub fn entry(&self, index: u64) -> u64 {
        // SAFETY: only IDA writes this tree, under an exclusive borrow.
        unsafe { xarray::xa_load(&self.xa, index) }
    }

    /// `ida_init`: initialize the XArray flags.  As upstream, the caller must
    /// destroy any previous contents before reinitializing a live allocator.
    pub fn init(&mut self) {
        self.xa.init_flags(IDA_INIT_FLAGS);
        self.warnings = 0;
    }

    pub fn ida_alloc(&mut self) -> i32 {
        self.ida_alloc_range(0, u32::MAX, GFP_KERNEL)
    }

    /// `ida_alloc_range`: allocate the lowest free ID in the inclusive range.
    /// The upper bound is clamped to `INT_MAX`, as in the pinned implementation.
    pub fn ida_alloc_range(&mut self, min: u32, max: u32, gfp: u32) -> i32 {
        if min > i32::MAX as u32 {
            return ENOSPC;
        }
        let max = max.min(i32::MAX as u32);
        let min = min as u64;
        let max = max as u64;
        if min > max {
            return ENOSPC;
        }

        // First try GFP_NOWAIT. On a miss the cache guard has been
        // dropped. Reserve a zeroed bitmap and restart at min, as at
        // lib/idr.c:466. The bounded pool has no reclaim policy.
        let mut spare = None;
        let result = match self.try_alloc_range(min, max, gfp, &mut spare) {
            Ok(id) => id,
            Err(NeedBitmap) => {
                let bitmap = bitmap_cache().alloc();
                if bitmap == 0 {
                    return ENOMEM;
                }
                spare = Some(bitmap);
                self.try_alloc_range(min, max, gfp, &mut spare)
                    .unwrap_or(ENOMEM)
            }
        };
        if let Some(unused) = spare {
            bitmap_cache().free(unused);
        }
        result
    }

    fn try_alloc_range(
        &mut self,
        min: u64,
        max: u64,
        gfp: u32,
        spare: &mut Option<u64>,
    ) -> Result<i32, NeedBitmap> {
        let mut index = min / IDA_BITMAP_BITS as u64;
        let mut bit = (min % IDA_BITMAP_BITS as u64) as usize;
        loop {
            if index * IDA_BITMAP_BITS as u64 + bit as u64 > max {
                return Ok(ENOSPC);
            }
            let entry = unsafe { load_entry(&self.xa, index) };
            if entry == 0 {
                if bit < BITS_PER_XA_VALUE as usize {
                    let value = xa_mk_value(1u64 << bit);
                    let error = unsafe { store_entry(&self.xa, index, value, gfp) };
                    if error != 0 {
                        return Ok(error);
                    }
                    return Ok((index * IDA_BITMAP_BITS as u64 + bit as u64) as i32);
                }
                let bitmap = take_bitmap(spare)?;
                unsafe { (*(bitmap as *mut IdaBitmap)).bitmap[bit / 64] |= 1u64 << (bit % 64) };
                let error = unsafe { store_entry(&self.xa, index, bitmap, gfp) };
                if error != 0 {
                    bitmap_cache().free(bitmap);
                    return Ok(error);
                }
                return Ok((index * IDA_BITMAP_BITS as u64 + bit as u64) as i32);
            }

            if xa_is_value(entry) {
                let mut value = xa_to_value(entry);
                if bit < BITS_PER_XA_VALUE as usize {
                    if let Some(found) = find_zero(value, bit, BITS_PER_XA_VALUE as usize) {
                        let id = index * IDA_BITMAP_BITS as u64 + found as u64;
                        if id > max {
                            return Ok(ENOSPC);
                        }
                        value |= 1u64 << found;
                        let error =
                            unsafe { store_entry(&self.xa, index, xa_mk_value(value), gfp) };
                        if error != 0 {
                            return Ok(error);
                        }
                        return Ok(id as i32);
                    }
                    // `find_next_zero_bit` returns BITS_PER_XA_VALUE when the
                    // value is full.  Check that candidate before allocating
                    // or publishing a bitmap; a range ending below it must not
                    // change the representation.
                    bit = BITS_PER_XA_VALUE as usize;
                    if index * IDA_BITMAP_BITS as u64 + bit as u64 > max {
                        return Ok(ENOSPC);
                    }
                }

                // A full value entry becomes a real bitmap.  Preserve the old
                // value in word zero and retry the allocation in that bitmap.
                let bitmap = take_bitmap(spare)?;
                unsafe { (*(bitmap as *mut IdaBitmap)).bitmap[0] = value };
                let error = unsafe { store_entry(&self.xa, index, bitmap, gfp) };
                if error != 0 {
                    bitmap_cache().free(bitmap);
                    return Ok(error);
                }
                let bitmap_ref = unsafe { &mut *(bitmap as *mut IdaBitmap) };
                if let Some(found) = find_zero_in_bitmap(bitmap_ref, bit) {
                    let id = index * IDA_BITMAP_BITS as u64 + found as u64;
                    if id > max {
                        return Ok(ENOSPC);
                    }
                    set_bitmap_bit(bitmap_ref, found);
                    if bitmap_ref.full() {
                        unsafe { clear_free_mark(&self.xa, index) };
                    }
                    return Ok(id as i32);
                }
                index += 1;
                bit = 0;
                continue;
            }

            if xa_is_node(entry) || entry & 3 != 0 {
                // `xa_load` normally resolves retry entries.  An internal
                // entry here is a model invariant violation, not an ID.
                return Ok(EINVAL);
            }

            let bitmap = unsafe { &mut *(entry as *mut IdaBitmap) };
            if let Some(found) = find_zero_in_bitmap(bitmap, bit) {
                let id = index * IDA_BITMAP_BITS as u64 + found as u64;
                if id > max {
                    return Ok(ENOSPC);
                }
                set_bitmap_bit(bitmap, found);
                if bitmap.full() {
                    unsafe { clear_free_mark(&self.xa, index) };
                }
                return Ok(id as i32);
            }
            index += 1;
            bit = 0;
        }
    }

    /// `ida_alloc_min`: allocate the lowest free ID at or above `min`.
    pub fn ida_alloc_min(&mut self, min: u32) -> i32 {
        self.ida_alloc_range(min, u32::MAX, GFP_KERNEL)
    }

    /// `ida_alloc_max`: allocate the lowest free ID no greater than `max`.
    pub fn ida_alloc_max(&mut self, max: u32) -> i32 {
        self.ida_alloc_range(0, max, GFP_KERNEL)
    }

    /// `ida_find_first_range`: return the lowest allocated ID in the
    /// inclusive range, or the pinned `-ENOENT`/`-EINVAL` error.
    pub fn ida_find_first_range(&self, min: u32, max: u32) -> i32 {
        if min > i32::MAX as u32 {
            return EINVAL;
        }
        let max = if max > i32::MAX as u32 {
            i32::MAX as u32
        } else {
            max
        };
        if min > max {
            return ENOENT;
        }

        let first_index = min as u64 / IDA_BITMAP_BITS as u64;
        let last_index = max as u64 / IDA_BITMAP_BITS as u64;
        let mut offset = ((min as u64) % IDA_BITMAP_BITS as u64) as usize;
        let mut state = XaState::new(&self.xa, first_index);
        let mut entry = unsafe { state.find(last_index) };
        while state.retry(entry) {
            entry = unsafe { state.find(last_index) };
        }
        let index = state.xa_index;
        unsafe { state.destroy() };
        if entry == 0 {
            return ENOENT;
        }
        if index > first_index {
            offset = 0;
        }

        let (bit, size) = if xa_is_value(entry) {
            let value = xa_to_value(entry);
            (
                find_set(value, offset, BITS_PER_XA_VALUE as usize)
                    .unwrap_or(BITS_PER_XA_VALUE as usize),
                BITS_PER_XA_VALUE as usize,
            )
        } else if entry != 0 && !xa_is_node(entry) && entry & 3 == 0 {
            let bitmap = unsafe { &*(entry as *const IdaBitmap) };
            (
                find_set_in_bitmap(bitmap, offset).unwrap_or(IDA_BITMAP_BITS as usize),
                IDA_BITMAP_BITS as usize,
            )
        } else {
            return ENOENT;
        };
        let id = index * IDA_BITMAP_BITS as u64 + bit as u64;
        if bit == size || id > max as u64 {
            ENOENT
        } else {
            id as i32
        }
    }

    /// `ida_find_first`: return the lowest allocated ID in the IDA.
    pub fn ida_find_first(&self) -> i32 {
        self.ida_find_first_range(0, u32::MAX)
    }

    /// `ida_exists`: test one ID through the pinned range lookup.
    pub fn ida_exists(&self, id: u32) -> bool {
        self.ida_find_first_range(id, id) == id as i32
    }

    /// `ida_free`: release one ID.  Invalid non-negative IDs retain the
    /// pinned warning-and-return behavior and are counted for the caller.
    pub fn ida_free(&mut self, id: i32) {
        if id < 0 {
            return;
        }
        let id = id as u64;
        if id > IDA_MAX_ID {
            self.warnings += 1;
            return;
        }
        let index = id / IDA_BITMAP_BITS as u64;
        let bit = (id % IDA_BITMAP_BITS as u64) as usize;
        let entry = unsafe { load_entry(&self.xa, index) };
        if xa_is_value(entry) {
            let mut value = xa_to_value(entry);
            if bit >= BITS_PER_XA_VALUE as usize || value & (1u64 << bit) == 0 {
                self.warnings += 1;
                return;
            }
            value &= !(1u64 << bit);
            let new_entry = if value == 0 { 0 } else { xa_mk_value(value) };
            let error = unsafe { store_entry(&self.xa, index, new_entry, GFP_KERNEL) };
            if error != 0 {
                self.warnings += 1;
            }
            return;
        }
        if entry == 0 || xa_is_node(entry) || entry & 3 != 0 {
            self.warnings += 1;
            return;
        }
        let bitmap = unsafe { &mut *(entry as *mut IdaBitmap) };
        if bit >= IDA_BITMAP_BITS as usize || bitmap.bitmap[bit / 64] & (1u64 << (bit % 64)) == 0 {
            self.warnings += 1;
            return;
        }
        bitmap.bitmap[bit / 64] &= !(1u64 << (bit % 64));
        unsafe { set_free_mark(&self.xa, index) };
        if bitmap.empty() {
            // The pin frees the bitmap before the NULL store.  A failed store
            // would leave a dangling entry, so fail loudly rather than hide it.
            bitmap_cache().free(entry);
            let error = unsafe { store_entry(&self.xa, index, 0, GFP_KERNEL) };
            assert_eq!(error, 0, "ida_free could not erase an empty bitmap");
        }
    }

    /// `ida_destroy`: release every bitmap and erase every entry.  Restarting
    /// at index zero after each erase avoids retaining a second ID registry.
    pub fn ida_destroy(&mut self) {
        loop {
            let mut state = XaState::new(&self.xa, 0);
            let entry = unsafe { state.find(u64::MAX) };
            let index = state.xa_index;
            unsafe { state.destroy() };
            if entry == 0 {
                break;
            }
            if !xa_is_value(entry) && entry != 0 && !xa_is_node(entry) && entry & 3 == 0 {
                bitmap_cache().free(entry);
            }
            let error = unsafe { store_entry(&self.xa, index, 0, GFP_KERNEL) };
            assert_eq!(error, 0, "ida_destroy could not erase an entry");
        }
    }

    pub fn is_allocated(&self, id: i32) -> bool {
        if id < 0 || id as u64 > IDA_MAX_ID {
            return false;
        }
        let id = id as u64;
        let index = id / IDA_BITMAP_BITS as u64;
        let bit = (id % IDA_BITMAP_BITS as u64) as usize;
        let entry = unsafe { load_entry(&self.xa, index) };
        if xa_is_value(entry) {
            return bit < BITS_PER_XA_VALUE as usize && xa_to_value(entry) & (1u64 << bit) != 0;
        }
        if entry == 0 || xa_is_node(entry) || entry & 3 != 0 {
            return false;
        }
        let bitmap = unsafe { &*(entry as *const IdaBitmap) };
        bit < IDA_BITMAP_BITS as usize && bitmap.bitmap[bit / 64] & (1u64 << (bit % 64)) != 0
    }

    pub fn is_empty(&self) -> bool {
        self.xa.is_empty()
    }

    pub fn warning_count(&self) -> u64 {
        self.warnings
    }
}

/// Lock-held `xas_load` used by the IDA operations.  Unlike the public
/// `xa_load` wrapper, this does not take an additional RCU read-side lock;
/// `ida_alloc_range` and `ida_free` already hold the XArray lock.
unsafe fn load_entry(xa: &XArray, index: u64) -> u64 {
    let mut state = XaState::new(xa, index);
    let mut entry = unsafe { state.load() };
    while state.retry(entry) {
        entry = unsafe { state.load() };
    }
    unsafe { state.destroy() };
    xarray::xa_zero_to_null(entry)
}

fn find_zero(word: u64, start: usize, end: usize) -> Option<usize> {
    (start..end).find(|bit| word & (1u64 << *bit) == 0)
}

fn find_set(word: u64, start: usize, end: usize) -> Option<usize> {
    (start..end).find(|bit| word & (1u64 << *bit) != 0)
}

fn find_set_in_bitmap(bitmap: &IdaBitmap, start: usize) -> Option<usize> {
    for word_index in start / 64..IDA_BITMAP_LONGS {
        let first = if word_index == start / 64 {
            start % 64
        } else {
            0
        };
        if let Some(offset) = find_set(bitmap.bitmap[word_index], first, 64) {
            return Some(word_index * 64 + offset);
        }
    }
    None
}

fn find_zero_in_bitmap(bitmap: &IdaBitmap, start: usize) -> Option<usize> {
    for word_index in start / 64..IDA_BITMAP_LONGS {
        let first = if word_index == start / 64 {
            start % 64
        } else {
            0
        };
        if let Some(offset) = find_zero(bitmap.bitmap[word_index], first, 64) {
            return Some(word_index * 64 + offset);
        }
    }
    None
}

fn set_bitmap_bit(bitmap: &mut IdaBitmap, bit: usize) {
    bitmap.bitmap[bit / 64] |= 1u64 << (bit % 64);
}

unsafe fn set_free_mark(xa: &XArray, index: u64) {
    let mut state = XaState::new(xa, index);
    unsafe { state.load() };
    unsafe { state.set_mark(xarray::XA_FREE_MARK) };
    unsafe { state.destroy() };
}

unsafe fn clear_free_mark(xa: &XArray, index: u64) {
    let mut state = XaState::new(xa, index);
    unsafe { state.load() };
    unsafe { state.clear_mark(xarray::XA_FREE_MARK) };
    unsafe { state.destroy() };
}

/// Store through `xas_store` with the pinned `xas_nomem` retry.  The old entry
/// is deliberately not needed by IDA; all callers inspect the resulting entry
/// through their own operation.
unsafe fn store_entry(xa: &XArray, index: u64, entry: u64, gfp: u32) -> i32 {
    let mut state = XaState::new(xa, index);
    loop {
        unsafe { state.store(entry) };
        let error = state.error();
        if error == 0 {
            unsafe { state.destroy() };
            return 0;
        }
        if error != ENOMEM {
            unsafe { state.destroy() };
            return error;
        }
        if !unsafe { state.nomem(gfp) } {
            unsafe { state.destroy() };
            return ENOMEM;
        }
    }
}

// Keep the old constant name out of the implementation: the pinned range is
// INT_MAX, not the former 16,384-bit model cap.
