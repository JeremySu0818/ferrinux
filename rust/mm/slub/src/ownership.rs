// SPDX-License-Identifier: GPL-2.0-only
//! Atomic ownership cells for shared SLUB lock operations.
//!
//! These cells are separate from the serialized lock records.  This keeps
//! the existing `Copy` lock/model types intact while giving shared callers
//! real `AtomicUsize` ownership transitions.

use crate::lock::SharedOwner;
use crate::sheaf::NR_POSSIBLE_CPUS;
use crate::slab::CACHE_CAP;

/// Owner cells for sheaf, node-list, and barn locks.
#[derive(Debug)]
pub struct Ownership {
    pub sheaf: [[SharedOwner; NR_POSSIBLE_CPUS]; CACHE_CAP],
    pub node: [SharedOwner; CACHE_CAP],
    pub barn: [SharedOwner; CACHE_CAP],
}

impl Ownership {
    /// All cells start unlocked.
    pub const fn new() -> Self {
        Self {
            sheaf: [const { [const { SharedOwner::new() }; NR_POSSIBLE_CPUS] }; CACHE_CAP],
            node: [const { SharedOwner::new() }; CACHE_CAP],
            barn: [const { SharedOwner::new() }; CACHE_CAP],
        }
    }
}

impl Default for Ownership {
    fn default() -> Self {
        Self::new()
    }
}
