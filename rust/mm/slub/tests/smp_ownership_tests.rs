// SPDX-License-Identifier: GPL-2.0-only
//! Shared ownership and owner-aware migration regressions.

use slub::cache::KmemCache;
use slub::lock::{SharedOwner, UNLOCKED_OWNER};
use slub::sheaf::SlubState;
use slub::slab::SlabError;
use std::sync::Arc;

#[test]
fn shared_owner_acquire_has_one_winner() {
    let lock = Arc::new(SharedOwner::new());
    let mut threads = Vec::new();
    for owner in 0..8usize {
        let lock = lock.clone();
        threads.push(std::thread::spawn(move || lock.trylock(owner)));
    }

    let mut winners = Vec::new();
    for (owner, thread) in (0..8usize).zip(threads) {
        if thread.join().unwrap() {
            winners.push(owner);
        }
    }
    assert_eq!(winners.len(), 1);
    let owner = lock.get();
    assert!(owner < 8);
    assert_ne!(owner, UNLOCKED_OWNER);

    assert_eq!(lock.unlock(owner + 1), Err(SlabError::LocalUnlockUnheld));
    assert_eq!(lock.get(), owner);
    lock.unlock(owner).unwrap();
    assert_eq!(lock.get(), UNLOCKED_OWNER);
}

#[test]
fn migration_checks_the_current_owners_lock() {
    let mut state = SlubState::new();
    let cache = state.registry.insert(KmemCache::new_zero()).unwrap();

    // CPU 1 owns the lock while CPU 0 is executing, so CPU 0 may migrate.
    assert!(state.sheaf_trylock_shared(cache, 0, 1));
    state.migrate_to(1).unwrap();
    assert_eq!(state.current_cpu, 1);

    // Once CPU 1 is executing, that same owner blocks migration back.
    assert_eq!(state.migrate_to(0), Err(SlabError::CpuMigrationBlocked(1)));
    assert_eq!(state.current_cpu, 1);

    state.sheaf_unlock_shared(cache, 0, 1).unwrap();
    state.migrate_to(0).unwrap();
    assert_eq!(state.current_cpu, 0);
}

#[test]
fn migration_restores_previous_cpu_on_callback_unwind() {
    let mut state = SlubState::new();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = state.with_cpu(1, |_| -> Result<(), SlabError> {
            panic!("distinguishing callback unwind");
        });
    }));

    assert!(result.is_err(), "the callback must unwind");
    assert_eq!(state.current_cpu, 0);
    assert_eq!(state.restore_error(), None);
}

#[test]
fn blocked_unwind_preserves_owner_and_allows_retry() {
    let mut state = SlubState::new();
    let cache = state.registry.insert(KmemCache::new_zero()).unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = state.with_cpu(1, |state| -> Result<(), SlabError> {
            state.sheaf_lock(cache).unwrap();
            panic!("blocked callback unwind");
        });
    }));

    assert!(result.is_err(), "the callback must unwind");
    assert_eq!(state.current_cpu, 1);
    assert!(state.sheaf_locks[cache as usize][1].held);
    assert_eq!(
        state.restore_error(),
        Some(SlabError::CpuMigrationBlocked(1))
    );

    // Recovery must not force migration through the held lock.  Releasing the
    // owner makes the same transition legal and lets the next consumer proceed.
    state.sheaf_unlock(cache).unwrap();
    state.migrate_to(0).unwrap();
    assert_eq!(state.current_cpu, 0);
}

#[test]
fn node_and_barn_shared_owner_words_are_independent() {
    let mut state = SlubState::new();
    let cache = state.registry.insert(KmemCache::new_zero()).unwrap();
    assert!(state.node_trylock_shared(cache, 2));
    assert_eq!(state.node_lists[cache as usize].list_lock.shared_owner(), 2);
    assert!(!state.node_trylock_shared(cache, 3));
    state.node_unlock_shared(cache, 2).unwrap();
    assert_eq!(
        state.node_lists[cache as usize].list_lock.shared_owner(),
        UNLOCKED_OWNER
    );

    assert!(state.barn_trylock_shared(cache, 3));
    assert_eq!(state.barns[cache as usize].lock.shared_owner(), 3);
    assert!(!state.barn_trylock_shared(cache, 2));
    state.barn_unlock_shared(cache, 3).unwrap();
    assert_eq!(
        state.barns[cache as usize].lock.shared_owner(),
        UNLOCKED_OWNER
    );
}

#[test]
fn node_and_barn_locks_reject_unrepresentable_outer_depth() {
    let mut node = slub::slab::NodeLists::new();
    node.preempt_depth = u32::MAX;
    assert_eq!(node.lock_irqsave(), Err(SlabError::PreemptDepthOverflow));
    assert!(!node.list_lock.held);
    assert_eq!(node.preempt_depth, u32::MAX);
    assert!(node.irq_enabled);
    assert_eq!(node.trylock_irqsave(), None);
    assert!(!node.list_lock.held);
    assert_eq!(node.preempt_depth, u32::MAX);
    assert!(node.irq_enabled);

    let mut barn = slub::sheaf::Barn::new();
    barn.preempt_depth = u32::MAX;
    assert_eq!(barn.lock_irqsave(), Err(SlabError::PreemptDepthOverflow));
    assert!(!barn.lock.held);
    assert_eq!(barn.preempt_depth, u32::MAX);
    assert!(barn.irq_enabled);
    assert_eq!(barn.trylock_irqsave(), None);
    assert!(!barn.lock.held);
    assert_eq!(barn.preempt_depth, u32::MAX);
    assert!(barn.irq_enabled);

    let mut cpu = slub::lock::CpuState::new();
    let mut cpu_lock = slub::lock::CpuLock::new();
    cpu.set_preempt_depth(u32::MAX);
    assert_eq!(
        cpu_lock.lock(&mut cpu),
        Err(SlabError::PreemptDepthOverflow)
    );
    assert!(!cpu_lock.held);
    assert_eq!(cpu.preempt_depth(), u32::MAX);
    assert!(!cpu_lock.trylock(&mut cpu));
    assert!(!cpu_lock.held);
    assert_eq!(cpu.preempt_depth(), u32::MAX);

    // Contention still takes precedence over preemption-depth overflow,
    // matching NodeLists::lock_irqsave and Barn::lock_irqsave.
    cpu_lock.held = true;
    assert_eq!(cpu_lock.lock(&mut cpu), Err(SlabError::LocalLockContended));
    assert_eq!(cpu.preempt_depth(), u32::MAX);
    cpu_lock.held = false;
    cpu.set_preempt_depth(0);
    cpu_lock.lock(&mut cpu).unwrap();
    assert!(cpu_lock.held);
    assert_eq!(cpu.preempt_depth(), 1);
    cpu_lock.unlock(&mut cpu).unwrap();
    assert!(!cpu_lock.held);
    assert_eq!(cpu.preempt_depth(), 0);
}

#[test]
fn shared_and_serialized_entries_exclude_each_other() {
    let mut state = SlubState::new();
    let cache = state.registry.insert(KmemCache::new_zero()).unwrap();
    let i = cache as usize;
    assert!(state.sheaf_trylock_shared(cache, 0, 1));
    assert!(!state.sheaf_trylock(cache));
    assert_eq!(state.sheaf_trylock_irqsave(cache), None);
    assert_eq!(state.cpus[0].preempt_depth(), 0);
    assert!(state.cpus[0].interrupts_enabled());
    state.sheaf_unlock_shared(cache, 0, 1).unwrap();
    let saved = state.sheaf_trylock_irqsave(cache).unwrap();
    assert!(!state.sheaf_trylock_shared(cache, 0, 1));
    assert!(state.sheaf_unlock_shared(cache, 0, 0).is_err());
    state.sheaf_unlock_irqrestore(cache, saved).unwrap();

    assert!(state.node_trylock_shared(cache, 1));
    assert!(state.barn_trylock_shared(cache, 1));
    assert_eq!(state.node_lists[i].trylock_irqsave(), None);
    assert_eq!(state.barns[i].trylock_irqsave(), None);
    assert_eq!(
        state.node_lists[i].lock_irqsave(),
        Err(SlabError::LocalLockContended)
    );
    assert_eq!(
        state.barns[i].lock_irqsave(),
        Err(SlabError::LocalLockContended)
    );
    state.node_unlock_shared(cache, 1).unwrap();
    state.barn_unlock_shared(cache, 1).unwrap();
    let node = state.node_lists[i].lock_irqsave().unwrap();
    let barn = state.barns[i].lock_irqsave().unwrap();
    assert!(!state.node_trylock_shared(cache, 1));
    assert!(!state.barn_trylock_shared(cache, 1));
    state.node_lists[i].unlock_irqrestore(node).unwrap();
    state.barns[i].unlock_irqrestore(barn).unwrap();
    assert!(state.node_unlock_shared(cache, UNLOCKED_OWNER).is_err());
}

#[test]
fn irqsave_excludes_migration_without_changing_preempt_nesting() {
    let mut state = SlubState::new();
    let outer = state.registry.insert(KmemCache::new_zero()).unwrap();
    let inner = state.registry.insert(KmemCache::new_zero()).unwrap();
    for enabled in [true, false] {
        state.cpus[0].set_interrupts_enabled(enabled);
        state.sheaf_lock(outer).unwrap();
        let saved = state.sheaf_trylock_irqsave(inner).unwrap();
        assert_eq!(saved, enabled);
        assert!(!state.cpus[0].interrupts_enabled());
        assert_eq!(state.cpus[0].preempt_depth(), 1);
        assert_eq!(state.sheaf_trylock_irqsave(inner), None);
        assert!(!state.cpus[0].interrupts_enabled());
        state.sheaf_unlock_irqrestore(inner, saved).unwrap();
        assert_eq!(state.cpus[0].preempt_depth(), 1);
        assert_eq!(state.cpus[0].interrupts_enabled(), enabled);
        state.sheaf_unlock(outer).unwrap();
    }
    state.cpus[0].set_interrupts_enabled(true);
    let saved = state.sheaf_trylock_irqsave(inner).unwrap();
    assert_eq!(state.cpus[0].preempt_depth(), 0);
    assert_eq!(state.migrate_to(1), Err(SlabError::CpuMigrationBlocked(0)));
    state.sheaf_unlock_irqrestore(inner, saved).unwrap();
    state.migrate_to(1).unwrap();
}

#[test]
fn migration_rejects_irq_disabled_context_without_a_lock() {
    let mut state = SlubState::new();
    state.cpus[0].set_interrupts_enabled(false);

    assert_eq!(state.migrate_to(1), Err(SlabError::CpuMigrationBlocked(0)));
    assert_eq!(state.current_cpu, 0);
    assert!(!state.cpus[0].interrupts_enabled());

    state.cpus[0].set_interrupts_enabled(true);
    state.migrate_to(1).unwrap();
    assert_eq!(state.current_cpu, 1);
}
