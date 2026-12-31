// SPDX-License-Identifier: GPL-2.0-only
//! Per-task I/O permission bitmap storage and range operations.
//!
//! The bounded owner is unshared. Bitmap sharing/fork copy-on-write remains an
//! explicit obligation; a refcount other than one is rejected by the caller
//! instead of being handled through an unsafe alias.

use alloc::{alloc::alloc, boxed::Box};
use core::alloc::Layout;
use core::sync::atomic::{AtomicU64, Ordering};

use crate::CredentialError;

pub const IO_BITMAP_BITS: u64 = 65_536;
pub const IO_BITMAP_LONGS: usize = IO_BITMAP_BITS as usize / u64::BITS as usize;
const IO_BITMAP_BYTES_PER_LONG: usize = core::mem::size_of::<u64>();

static IO_BITMAP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Return the next global bitmap sequence number, matching
/// `atomic64_inc_return`.
pub fn next_sequence() -> u64 {
    IO_BITMAP_SEQUENCE
        .fetch_add(1, Ordering::SeqCst)
        .wrapping_add(1)
}

/// Validate the pinned `(from + num <= from) || (from + num > IO_BITMAP_BITS)`
/// rejection, including overflow and the zero-length case.
pub fn validate_range(from: u64, num: u64) -> Result<(), CredentialError> {
    let Some(end) = from.checked_add(num) else {
        return Err(CredentialError::InvalidId);
    };
    if end <= from || end > IO_BITMAP_BITS {
        return Err(CredentialError::InvalidId);
    }
    Ok(())
}

/// An owned, unshared I/O permission bitmap.
#[repr(C)]
pub struct IoBitmap {
    pub sequence: u64,
    pub refcount: u32,
    pub max: u32,
    words: [u64; IO_BITMAP_LONGS],
}

impl IoBitmap {
    /// Allocate the Linux header and permission bits together. Initialize
    /// directly in the allocation to avoid a bitmap-sized syscall stack frame.
    pub fn new() -> Result<Box<Self>, CredentialError> {
        // SAFETY: Self is nonzero-sized. The global allocator supplies the
        // exact Box layout or null. Only raw field writes occur before all
        // fields are initialized. Each word admits the all-ones pattern.
        // No aliases escape and Box takes sole ownership for deallocation.
        unsafe {
            let ptr = alloc(Layout::new::<Self>()).cast::<Self>();
            if ptr.is_null() {
                return Err(CredentialError::OutOfMemory);
            }
            (&raw mut (*ptr).sequence).write(0);
            (&raw mut (*ptr).refcount).write(1);
            (&raw mut (*ptr).max).write(0);
            (&raw mut (*ptr).words).write_bytes(0xff, 1);
            Ok(Box::from_raw(ptr))
        }
    }

    pub fn words(&self) -> &[u64] {
        &self.words
    }

    pub fn words_mut(&mut self) -> &mut [u64] {
        &mut self.words
    }

    /// Set or clear a validated range. `turn_on=true` clears permission bits;
    /// `turn_on=false` sets them, matching `bitmap_clear`/`bitmap_set`.
    pub fn set_range(&mut self, from: u64, num: u64, turn_on: bool) -> Result<(), CredentialError> {
        validate_range(from, num)?;
        let end = from + num;
        for bit in from..end {
            let word = &mut self.words[(bit / 64) as usize];
            let mask = 1u64 << (bit % 64);
            if turn_on {
                *word &= !mask;
            } else {
                *word |= mask;
            }
        }
        Ok(())
    }

    /// Recompute the dirty byte count. Returns true when every permission bit
    /// is set, which is the pinned `io_bitmap_exit` condition.
    pub fn update_max(&mut self) -> bool {
        let mut max_long = None;
        for (index, &word) in self.words.iter().enumerate() {
            if word != u64::MAX {
                max_long = Some(index);
            }
        }
        let Some(max_long) = max_long else {
            return true;
        };
        self.max = ((max_long + 1) * IO_BITMAP_BYTES_PER_LONG) as u32;
        false
    }
}
