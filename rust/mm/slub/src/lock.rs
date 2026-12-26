// SPDX-License-Identifier: GPL-2.0-only
//! Per-CPU sheaf locks and shared ownership cells.
//!
//! The serialized `held` flag and preemption/IRQ accounting retain the
//! existing single-threaded model.  `SharedOwner` provides real atomic owner
//! identity for concurrent lock operations and owner-aware migration; it is
//! stored separately from the lock records so no shared `u64`/`usize` field
//! is cast to an atomic type.

use core::sync::atomic::{AtomicUsize, Ordering};

use crate::slab::SlabError;

/// Owner value used for an unlocked lock.  CPU owner IDs start at zero.
pub const UNLOCKED_OWNER: usize = usize::MAX;

/// The per-CPU interrupt/preemption state and owner identity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CpuState {
    /// Whether interrupts are enabled on this CPU.
    pub interrupts_enabled: bool,
    /// The preemption nesting depth (0 = preemptible).
    pub preempt_depth: u32,
    /// Owner identity used by shared lock operations.
    pub owner: usize,
}

impl CpuState {
    /// A CPU with interrupts enabled, preemption on, and owner zero.
    pub const fn new() -> Self {
        Self::with_owner(0)
    }

    /// Construct CPU state with a distinct owner identity.
    pub const fn with_owner(owner: usize) -> Self {
        Self {
            interrupts_enabled: true,
            preempt_depth: 0,
            owner,
        }
    }
}

/// One `local_trylock_t` (the per-cache `cpu_sheaves->lock`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CpuLock {
    pub held: bool,
}

impl CpuLock {
    /// The unlocked initial state (`local_trylock_init`).
    pub const fn new() -> Self {
        Self { held: false }
    }

    /// `local_trylock()`: acquire without blocking.  On success preemption
    /// is disabled; on failure (already held) nothing changes.
    pub fn trylock(&mut self, cpu: &mut CpuState) -> bool {
        if self.held {
            return false;
        }
        self.held = true;
        cpu.preempt_depth = cpu.preempt_depth.saturating_add(1);
        true
    }

    /// `local_trylock_irqsave()`: as `trylock`, also disabling interrupts
    /// and returning the saved enabled state.
    pub fn trylock_irqsave(&mut self, cpu: &mut CpuState) -> Option<bool> {
        if self.held {
            return None;
        }
        self.held = true;
        cpu.preempt_depth = cpu.preempt_depth.saturating_add(1);
        let saved = cpu.interrupts_enabled;
        cpu.interrupts_enabled = false;
        Some(saved)
    }

    /// `local_lock()`: acquire or fail loud (the single-threaded model
    /// cannot block; a held lock here is reentrancy).
    pub fn lock(&mut self, cpu: &mut CpuState) -> Result<(), SlabError> {
        if !self.trylock(cpu) {
            return Err(SlabError::LocalLockContended);
        }
        Ok(())
    }

    /// `local_lock_irqsave()`: blocking form of the IRQ-save trylock;
    /// returns the saved interrupt state.
    pub fn lock_irqsave(&mut self, cpu: &mut CpuState) -> Result<bool, SlabError> {
        self.trylock_irqsave(cpu)
            .ok_or(SlabError::LocalLockContended)
    }

    /// `local_unlock()`: release, restoring one preemption level.
    /// Unlocking a free lock is a model violation.
    pub fn unlock(&mut self, cpu: &mut CpuState) -> Result<(), SlabError> {
        if !self.held {
            return Err(SlabError::LocalUnlockUnheld);
        }
        self.held = false;
        cpu.preempt_depth = cpu.preempt_depth.saturating_sub(1);
        Ok(())
    }

    /// `local_unlock_irqrestore()`: release and restore the interrupt state
    /// saved by `trylock_irqsave`/`lock_irqsave`.
    pub fn unlock_irqrestore(
        &mut self,
        cpu: &mut CpuState,
        saved_enabled: bool,
    ) -> Result<(), SlabError> {
        self.unlock(cpu)?;
        cpu.interrupts_enabled = saved_enabled;
        Ok(())
    }
}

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

    /// Set the owner during serialized lock acquisition/release.
    pub(crate) fn set(&self, owner: usize) {
        self.owner.store(owner, Ordering::Release);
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
