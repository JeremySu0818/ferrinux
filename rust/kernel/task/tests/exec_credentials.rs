// SPDX-License-Identifier: GPL-2.0-only
use std::sync::Mutex;

use task::credential;
use task::exec::{prepare_exec_initramfs, ExecFile, S_ISGID, S_ISUID, S_IXGRP};
use task::CredentialError;

static TEST_LOCK: Mutex<()> = Mutex::new(());

const REGULAR: u32 = 0o100000;
const EXEC: u32 = 0o755;

fn boot_init() {
    task::boot_task_pool(1);
    task::create_init_task().unwrap();
}

fn current_handles() -> (u64, u64) {
    let task = task::current();
    (task.user_handle(), task.ucount_handle())
}

#[test]
fn ordinary_and_setid_commits_publish_the_prepared_credentials() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let cases = [
        (ExecFile::new(REGULAR | EXEC, 0, 0), 0, (0, 0, 0, 0)),
        (
            ExecFile::new(REGULAR | S_ISUID | EXEC, 1000, 0),
            1,
            (0, 1000, 0, 0),
        ),
        (
            ExecFile::new(REGULAR | S_ISGID | EXEC, 0, 1000),
            1,
            (0, 0, 0, 1000),
        ),
        (
            ExecFile::new(REGULAR | S_ISGID | (EXEC & !S_IXGRP), 0, 1000),
            0,
            (0, 0, 0, 0),
        ),
    ];

    for (file, secure, ids) in cases {
        boot_init();
        let prepared = prepare_exec_initramfs(file).unwrap();
        assert_eq!(prepared.secure(), secure);
        let expected = *prepared.cred();
        prepared.commit().unwrap();
        let current = task::current_cred().unwrap();
        assert_eq!(current, expected);
        assert_eq!((current.uid, current.euid, current.gid, current.egid), ids);
    }
}

#[test]
fn stale_commit_preserves_the_concurrent_credential_and_retry_succeeds() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let transition =
        prepare_exec_initramfs(ExecFile::new(REGULAR | S_ISUID | EXEC, 1000, 0)).unwrap();

    // A consistent concurrent GID transition changes the expected snapshot
    // without changing the user/ucount handles.
    task::set_current_gid(77).unwrap();
    let concurrent = task::current_cred().unwrap();
    assert_eq!(transition.commit(), Err(CredentialError::Busy));
    assert_eq!(task::current_cred().unwrap(), concurrent);
    let (root_user, root_ucounts) = current_handles();
    assert_eq!(credential::user_refcount(root_user), Some(1));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(1));

    let retry = prepare_exec_initramfs(ExecFile::new(REGULAR | EXEC, 0, 0)).unwrap();
    retry.commit().unwrap();
    let current = task::current_cred().unwrap();
    assert_eq!(
        (current.gid, current.egid, current.sgid, current.fsgid),
        (77, 77, 77, 77)
    );
}
