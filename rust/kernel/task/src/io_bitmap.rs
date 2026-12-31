// SPDX-License-Identifier: GPL-2.0-only
//! Per-task I/O permission bitmap storage and range operations.
//!
//! The bounded owner is unshared. Bitmap sharing/fork copy-on-write remains an
//! explicit obligation; a refcount other than one is rejected by the caller
//! instead of being handled through an unsafe alias.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicU64, Ordering};

use crate::CredentialError;

pub const IO_BITMAP_BITS: u64 = 65_536;
pub const IO_BITMAP_LONGS: usize = 1025;
const IO_BITMAP_BYTES_PER_LONG: usize = core::mem::size_of::<u64>();

static IO_BITMAP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Return the next global bitmap sequence number, matching
/// `atomic64_inc_return`.
pub fn next_sequence() -> u64 {
    IO_BITMAP_SEQUENCE.fetch_add(1, Ordering::SeqCst) + 1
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
pub struct IoBitmap {
    words: Vec<u64>,
    /// Dirty byte count used for the TSS update, in bytes.
    pub max: usize,
    /// Global sequence used to force a TSS refresh.
    pub sequence: u64,
    /// The bounded model has one owner. Other values are rejected by callers.
    pub refcount: usize,
}

impl IoBitmap {
    /// Allocate the full bitmap with all permissions denied. The allocation is
    /// fallible and happens only for the first enabling `ioperm` call.
    pub fn new() -> Result<Self, CredentialError> {
        let mut words = Vec::new();
        words
            .try_reserve(IO_BITMAP_LONGS)
            .map_err(|_| CredentialError::OutOfMemory)?;
        words.resize(IO_BITMAP_LONGS, u64::MAX);
        Ok(Self {
            words,
            max: 0,
            sequence: 0,
            refcount: 1,
        })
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
        self.max = (max_long + 1) * IO_BITMAP_BYTES_PER_LONG;
        false
    }
}
