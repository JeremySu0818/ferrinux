// SPDX-License-Identifier: GPL-2.0-only
//! Per-CPU sheaf locks and shared ownership cells.
//!
//! Serialized acquisition needs exclusive access to the lock. Shared
//! callers may race each other, but cannot enter while that borrow is
//! live. Check the other mode on entry because ownership outlives the
//! borrow used to acquire it.
pub use crate::ownership::SharedOwner;
use crate::slab::SlabError;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Owner value used for an unlocked lock.  CPU owner IDs start at zero.
pub const UNLOCKED_OWNER: usize = usize::MAX;

/// Increment a serialized preemption-depth field without losing the outer
/// nesting level at the model's representational limit.
pub(crate) fn checked_preempt_increment(depth: &mut u32) -> Result<(), SlabError> {
    let next = depth
        .checked_add(1)
        .ok_or(SlabError::PreemptDepthOverflow)?;
    *depth = next;
    Ok(())
}

/// The per-CPU interrupt/preemption state and owner identity.
#[derive(Debug)]
pub struct CpuState {
    /// Whether interrupts are enabled on this CPU.  The word is atomic so
    /// the elected delivery owner can save and restore it through a shared
    /// read guard; serialized callers use the `&mut self` setter below.
    interrupts_enabled: AtomicBool,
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
            interrupts_enabled: AtomicBool::new(true),
            preempt_depth: AtomicU32::new(0),
            owner,
        }
    }

    /// Read the per-CPU interrupt-enabled word with acquire ordering.
    pub fn interrupts_enabled(&self) -> bool {
        self.interrupts_enabled.load(Ordering::SeqCst)
    }

    /// Set the interrupt-enabled word during a serialized IRQ transition.
    pub fn set_interrupts_enabled(&mut self, enabled: bool) {
        self.interrupts_enabled.store(enabled, Ordering::SeqCst);
    }

    /// Atomically replace the word for the elected delivery owner and return
    /// the saved state.  Whole-state/model mutation remains separately guarded.
    pub(crate) fn replace_interrupts_enabled(&self, enabled: bool) -> bool {
        self.interrupts_enabled.swap(enabled, Ordering::SeqCst)
    }

    /// Restore the saved word for the elected delivery owner.
    pub(crate) fn restore_interrupts_enabled(&self, enabled: bool) {
        self.interrupts_enabled.store(enabled, Ordering::SeqCst);
    }

    /// Read the preemption nesting depth with relaxed ordering.
    pub fn preempt_depth(&self) -> u32 {
        self.preempt_depth.load(Ordering::Relaxed)
    }

    /// Set the preemption nesting depth with relaxed ordering.
    pub fn set_preempt_depth(&self, value: u32) {
        self.preempt_depth.store(value, Ordering::Relaxed);
    }

    pub(crate) fn add_preempt_depth(&self) -> Result<(), SlabError> {
        if !self.try_disable_preempt() {
            return Err(SlabError::PreemptDepthOverflow);
        }
        Ok(())
    }

    // A trylock must be able to undo exactly its own increment on contention.
    // Refuse an unrepresentable nesting level instead of losing the outer one.
    pub(crate) fn try_disable_preempt(&self) -> bool {
        self.preempt_depth
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .is_ok()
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
            interrupts_enabled: AtomicBool::new(false),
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
        if !cpu.try_disable_preempt() {
            return false;
        }
        if self.busy() {
            cpu.sub_preempt_depth();
            return false;
        }
        self.held = true;
        true
    }

    /// Non-RT `__local_trylock_irqsave` brackets the ownership check
    /// with IRQ exclusion alone (local_lock_internal.h:162-177).
    pub fn trylock_irqsave(&mut self, cpu: &mut CpuState) -> Option<bool> {
        let saved = cpu.replace_interrupts_enabled(false);
        if self.busy() {
            cpu.restore_interrupts_enabled(saved);
            return None;
        }
        self.held = true;
        Some(saved)
    }

    /// `local_lock()`: acquire or fail loud (the single-threaded model
    /// cannot block; a held lock here is reentrancy). Contention takes
    /// precedence over preemption-depth overflow, matching node/barn locks.
    pub fn lock(&mut self, cpu: &mut CpuState) -> Result<(), SlabError> {
        if self.busy() {
            return Err(SlabError::LocalLockContended);
        }
        cpu.add_preempt_depth()?;
        self.held = true;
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
        self.release()?;
        cpu.sub_preempt_depth();
        Ok(())
    }

    fn release(&mut self) -> Result<(), SlabError> {
        if !self.held {
            return Err(SlabError::LocalUnlockUnheld);
        }
        self.held = false;
        Ok(())
    }

    /// `local_unlock_irqrestore()`: release and restore the interrupt state
    /// saved by `trylock_irqsave`/`lock_irqsave`.
    pub fn unlock_irqrestore(
        &mut self,
        cpu: &mut CpuState,
        saved_enabled: bool,
    ) -> Result<(), SlabError> {
        self.release()?;
        cpu.restore_interrupts_enabled(saved_enabled);
        Ok(())
    }
}
