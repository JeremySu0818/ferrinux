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
fn node_and_barn_shared_owner_words_are_independent() {
    let mut state = SlubState::new();
    let cache = state.registry.insert(KmemCache::new_zero()).unwrap();
    assert!(state.node_trylock_shared(cache, 2));
    assert_eq!(state.ownership.node[cache as usize].get(), 2);
    assert!(!state.node_trylock_shared(cache, 3));
    state.node_unlock_shared(cache, 2).unwrap();
    assert_eq!(state.ownership.node[cache as usize].get(), UNLOCKED_OWNER);

    assert!(state.barn_trylock_shared(cache, 3));
    assert_eq!(state.ownership.barn[cache as usize].get(), 3);
    assert!(!state.barn_trylock_shared(cache, 2));
    state.barn_unlock_shared(cache, 3).unwrap();
    assert_eq!(state.ownership.barn[cache as usize].get(), UNLOCKED_OWNER);
}
