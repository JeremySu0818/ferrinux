// SPDX-License-Identifier: GPL-2.0-only
//! Per-CPU sheaf locks and shared ownership cells.
//!
//! Serialized acquisition needs exclusive access to the lock. Shared
//! callers may race each other, but cannot enter while that borrow is
//! live. Check the other mode on entry because ownership outlives the
//! borrow used to acquire it.
pub use crate::ownership::SharedOwner;
use crate::slab::SlabError;
use core::sync::atomic::{AtomicU32, Ordering};

/// Owner value used for an unlocked lock.  CPU owner IDs start at zero.
pub const UNLOCKED_OWNER: usize = usize::MAX;

/// The per-CPU interrupt/preemption state and owner identity.
#[derive(Debug)]
pub struct CpuState {
    /// Whether interrupts are enabled on this CPU.
    pub interrupts_enabled: bool,
    /// The preemption nesting depth (0 = preemptible).
    pub preempt_depth: AtomicU32,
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
            preempt_depth: AtomicU32::new(0),
            owner,
        }
    }

    /// Read the preemption nesting depth with relaxed ordering.
    pub fn preempt_depth(&self) -> u32 {
        self.preempt_depth.load(Ordering::Relaxed)
    }

    /// Set the preemption nesting depth with relaxed ordering.
    pub fn set_preempt_depth(&self, value: u32) {
        self.preempt_depth.store(value, Ordering::Relaxed);
    }

    pub(crate) fn add_preempt_depth(&self) {
        self.update_preempt_depth(|value| value.saturating_add(1));
    }

    pub(crate) fn sub_preempt_depth(&self) {
        self.update_preempt_depth(|value| value.saturating_sub(1));
    }

    fn update_preempt_depth(&self, update: impl Fn(u32) -> u32) {
        let mut current = self.preempt_depth.load(Ordering::Relaxed);
        loop {
            let desired = update(current);
            match self.preempt_depth.compare_exchange_weak(
                current,
                desired,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return,
                Err(actual) => current = actual,
            }
        }
    }
}

impl Default for CpuState {
    fn default() -> Self {
        Self {
            interrupts_enabled: false,
            preempt_depth: AtomicU32::new(0),
            owner: 0,
        }
    }
}

/// One `local_trylock_t` (the per-cache `cpu_sheaves->lock`).
#[derive(Debug, Default)]
pub struct CpuLock {
    pub held: bool,
    shared: SharedOwner,
}

impl CpuLock {
    /// The unlocked initial state (`local_trylock_init`).
    pub const fn new() -> Self {
        Self {
            held: false,
            shared: SharedOwner::new(),
        }
    }

    pub(crate) fn busy(&self) -> bool {
        self.held || self.shared_owner() != UNLOCKED_OWNER
    }

    pub fn shared_owner(&self) -> usize {
        self.shared.get()
    }

    pub(crate) fn trylock_shared(&self, owner: usize) -> bool {
        !self.held && self.shared.trylock(owner)
    }

    pub(crate) fn unlock_shared(&self, owner: usize) -> Result<(), SlabError> {
        self.shared.unlock(owner)
    }

    /// `local_trylock()`: acquire without blocking.  On success preemption
    /// is disabled; on failure (already held) nothing changes.
    pub fn trylock(&mut self, cpu: &mut CpuState) -> bool {
        if self.busy() {
            return false;
        }
        self.held = true;
        cpu.add_preempt_depth();
        true
    }

    /// `local_trylock_irqsave()`: as `trylock`, also disabling interrupts
    /// and returning the saved enabled state.
    pub fn trylock_irqsave(&mut self, cpu: &mut CpuState) -> Option<bool> {
        if self.busy() {
            return None;
        }
        self.held = true;
        cpu.add_preempt_depth();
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
        cpu.sub_preempt_depth();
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
