// SPDX-License-Identifier: GPL-2.0-only
//! Atomic ownership embedded in each SLUB lock.
use crate::{lock::UNLOCKED_OWNER, slab::SlabError};
use core::sync::atomic::{AtomicUsize, Ordering};

/// An actual atomic owner cell used by shared lock operations.
#[derive(Debug)]
pub struct SharedOwner {
    owner: AtomicUsize,
}

impl SharedOwner {
    /// Unlocked owner cell.
    pub const fn new() -> Self {
        Self {
            owner: AtomicUsize::new(UNLOCKED_OWNER),
        }
    }

    /// Current owner identity.
    pub fn get(&self) -> usize {
        self.owner.load(Ordering::Acquire)
    }

    /// Atomically acquire `owner` if the cell is unlocked.
    pub fn trylock(&self, owner: usize) -> bool {
        if owner == UNLOCKED_OWNER {
            return false;
        }
        self.owner
            .compare_exchange(UNLOCKED_OWNER, owner, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    /// Atomically release `owner`, failing if another owner holds the cell.
    pub fn unlock(&self, owner: usize) -> Result<(), SlabError> {
        if owner == UNLOCKED_OWNER {
            return Err(SlabError::LocalUnlockUnheld);
        }
        self.owner
            .compare_exchange(owner, UNLOCKED_OWNER, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| ())
            .map_err(|_| SlabError::LocalUnlockUnheld)
    }
}

impl Default for SharedOwner {
    fn default() -> Self {
        Self::new()
    }
}
