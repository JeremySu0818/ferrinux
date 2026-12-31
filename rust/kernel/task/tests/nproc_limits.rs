// SPDX-License-Identifier: GPL-2.0-only
use std::sync::Mutex;

use task::{Cred, CredentialError};

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn boot_with_nproc(value: u64) {
    task::boot_task_pool(1);
    task::set_init_nproc_rlimit(value);
    task::create_init_task().unwrap();
}

#[test]
fn lowering_and_invalid_pairs_are_atomic() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_with_nproc(100);
    let actor = task::current_cred().unwrap();
    let mut task = task::current_task_mut().unwrap();
    assert_eq!(task.update_nproc_limit(&actor, 40, 60), Ok(()));
    assert_eq!(task.rlimit_nproc_pair(), Some((40, 60)));
    assert_eq!(
        task.update_nproc_limit(&actor, 70, 60),
        Err(CredentialError::InvalidId)
    );
    assert_eq!(task.rlimit_nproc_pair(), Some((40, 60)));
}

#[test]
fn unprivileged_increase_is_denied_but_lowering_is_allowed() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_with_nproc(100);
    let unprivileged = Cred::new(1000, 1000);
    let mut task = task::current_task_mut().unwrap();
    assert_eq!(
        task.update_nproc_limit(&unprivileged, 50, 200),
        Err(CredentialError::PermissionDenied)
    );
    assert_eq!(task.rlimit_nproc_pair(), Some((100, 100)));
    assert_eq!(task.update_nproc_limit(&unprivileged, 50, 60), Ok(()));
    assert_eq!(task.rlimit_nproc_pair(), Some((50, 60)));
}

#[test]
fn privileged_increase_publishes_both_fields() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_with_nproc(100);
    let actor = Cred::root();
    let mut task = task::current_task_mut().unwrap();
    assert_eq!(task.update_nproc_limit(&actor, 120, 200), Ok(()));
    assert_eq!(task.rlimit_nproc_pair(), Some((120, 200)));
    assert_eq!(task.rlimit_nproc(), Some(120));
    assert_eq!(task.rlimit_nproc_max(), Some(200));
}

#[test]
fn missing_producer_fails_closed() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    task::create_init_task().unwrap();
    let actor = task::current_cred().unwrap();
    let mut task = task::current_task_mut().unwrap();
    assert_eq!(
        task.update_nproc_limit(&actor, 1, 1),
        Err(CredentialError::NotCreated)
    );
    assert_eq!(task.rlimit_nproc_pair(), None);
}
