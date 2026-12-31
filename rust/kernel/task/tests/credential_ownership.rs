// SPDX-License-Identifier: GPL-2.0-only
use std::sync::Mutex;

use task::credential::{self, PreparedCreds, UcountRlimitType, UcountType};
use task::{Cred, CredentialError};

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn boot_init() {
    task::boot_task_pool(1);
    task::create_init_task().unwrap();
}

fn boot_with_nproc(maximum: u64) {
    task::boot_task_pool(1);
    task::set_init_nproc_rlimit(maximum);
    task::create_init_task().unwrap();
}

fn current_handles() -> (u64, u64) {
    let task = task::current();
    (task.user_handle(), task.ucount_handle())
}

#[test]
fn registry_reuses_objects_and_releases_final_owners() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let (root_user, root_ucounts) = current_handles();
    assert_eq!(credential::user_refcount(root_user), Some(1));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(1));
    assert_eq!(credential::registry_len(), (1, 1));

    let mut prepared = credential::prepare_creds().unwrap();
    assert_eq!(credential::user_refcount(root_user), Some(2));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(2));
    prepared.cred_mut().uid = 1000;
    prepared.cred_mut().euid = 1000;
    prepared.cred_mut().suid = 1000;
    prepared.cred_mut().fsuid = 1000;
    prepared.set_user().unwrap();
    prepared.set_cred_ucounts().unwrap();
    let new_user = prepared.cred().uid as u64 + 1;
    assert_eq!(credential::user_refcount(new_user), Some(1));
    assert_eq!(credential::ucount_refcount(new_user), Some(1));
    assert_eq!(credential::user_refcount(root_user), Some(1));
    prepared.commit().unwrap();
    assert_eq!(credential::user_refcount(root_user), Some(0));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(0));
    assert_eq!(credential::user_refcount(new_user), Some(1));
    assert_eq!(credential::registry_len(), (2, 2));

    let prepared = credential::prepare_creds().unwrap();
    assert_eq!(credential::user_refcount(new_user), Some(2));
    drop(prepared);
    assert_eq!(credential::user_refcount(new_user), Some(1));
    assert_eq!(credential::registry_len(), (2, 2));
}

#[test]
fn prepare_lsm_denial_and_stale_commit_are_atomic() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let (root_user, root_ucounts) = current_handles();
    let original = task::current_cred().unwrap();

    let mut prepare_hook_calls = 0;
    let result = credential::prepare_creds_with_hook(Some(&mut |_, _| {
        prepare_hook_calls += 1;
        -1
    }));
    assert!(matches!(result, Err(CredentialError::Security(-1))));
    assert_eq!(prepare_hook_calls, 1);
    assert_eq!(credential::user_refcount(root_user), Some(1));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(1));
    assert_eq!(task::current_cred().unwrap(), original);

    let mut prepared = credential::prepare_creds().unwrap();
    prepared.cred_mut().uid = 1000;
    let rc = credential::security_task_fix_setuid(
        Some(&mut |_, _, _| -1),
        prepared.cred_mut(),
        &original,
        credential::LSM_SETID_RE,
    );
    assert_eq!(rc, -1);
    drop(prepared);
    assert_eq!(credential::user_refcount(root_user), Some(1));
    assert_eq!(task::current_cred().unwrap(), original);

    let stale = credential::prepare_creds().unwrap();
    {
        let mut task = task::current_task_mut().unwrap();
        task.cred.gid = 77;
    }
    assert_eq!(stale.commit(), Err(CredentialError::Busy));
    assert_eq!(credential::user_refcount(root_user), Some(1));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(1));
}

#[test]
fn ucount_counters_and_initial_nproc_are_live() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let (_, handle) = current_handles();
    assert_eq!(
        credential::ucount_rlimit(handle, UcountRlimitType::NProc),
        Some(1)
    );
    credential::inc_ucount(handle, UcountType::UserNamespaces).unwrap();
    assert_eq!(
        credential::ucount_value(handle, UcountType::UserNamespaces),
        Some(1)
    );
    credential::dec_ucount(handle, UcountType::UserNamespaces);
    assert_eq!(
        credential::ucount_value(handle, UcountType::UserNamespaces),
        Some(0)
    );
    assert_eq!(
        credential::inc_ucount(0, UcountType::UserNamespaces),
        Err(CredentialError::InvalidHandle)
    );
}

#[test]
fn prepared_security_blob_is_copied_before_hooks() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    {
        let mut task = task::current_task_mut().unwrap();
        task.cred.security.sid = 42;
        task.cred.security.osid = 41;
    }
    let mut seen = None;
    let prepared = credential::prepare_creds_with_hook(Some(&mut |new, old| {
        seen = Some((new.security.sid, old.security.sid));
        0
    }))
    .unwrap();
    assert_eq!(seen, Some((42, 42)));
    assert_eq!(prepared.cred().security.osid, 41);
    drop(prepared);
}

#[test]
fn prepared_type_is_send_for_registry_ownership() {
    fn assert_send<T: Send>() {}
    assert_send::<PreparedCreds>();
    assert_send::<Cred>();
}

#[test]
fn setreuid_root_transition_and_denied_atomicity() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_with_nproc(1024);
    let (root_user, root_ucounts) = current_handles();
    assert_eq!(task::credential::set_current_reuid(1000, 1000), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.uid, cred.euid, cred.suid, cred.fsuid),
        (1000, 1000, 1000, 1000)
    );
    assert_eq!((cred.caps, cred.cap_permitted, cred.cap_ambient), (0, 0, 0));
    let (new_user, new_ucounts) = current_handles();
    assert_ne!(new_user, root_user);
    assert_eq!(credential::user_refcount(root_user), Some(0));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(0));
    assert_eq!(credential::user_refcount(new_user), Some(1));
    assert_eq!(credential::ucount_refcount(new_ucounts), Some(1));

    assert_eq!(
        task::credential::set_current_reuid(0, 0),
        Err(CredentialError::PermissionDenied)
    );
    assert_eq!(task::current_cred().unwrap(), cred);
    assert_eq!(
        task::credential::set_current_reuid(u32::MAX, u32::MAX),
        Ok(())
    );
}

#[test]
fn setreuid_requires_the_nproc_producer() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let before = task::current_cred().unwrap();
    let (root_user, root_ucounts) = current_handles();
    assert_eq!(
        task::credential::set_current_reuid(1000, 1000),
        Err(CredentialError::Again)
    );
    assert_eq!(task::current_cred().unwrap(), before);
    assert_eq!(credential::user_refcount(root_user), Some(1));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(1));
}

#[test]
fn setreuid_nproc_flag_uses_the_real_counter() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_with_nproc(0);
    let mut prepared = credential::prepare_creds().unwrap();
    prepared.cred_mut().uid = 1000;
    prepared.set_user().unwrap();
    prepared.set_cred_ucounts().unwrap();
    let new_ucounts = prepared.ucount_handle();
    credential::inc_rlimit_ucounts(new_ucounts, UcountRlimitType::NProc, 1);
    {
        let mut task = task::current_task_mut().unwrap();
        credential::flag_nproc_exceeded(&prepared, &mut task, 0);
        assert_ne!(task.flags() & credential::PF_NPROC_EXCEEDED, 0);
    }
    drop(prepared);
    assert_eq!(credential::registry_len(), (1, 1));
}
