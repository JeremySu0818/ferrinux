// SPDX-License-Identifier: GPL-2.0-only
use std::sync::Mutex;

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn boot_init() {
    task::boot_task_pool(1);
    task::set_init_nproc_rlimit(1024);
    task::create_init_task().unwrap();
}

#[test]
fn root_drop_and_denied_return_preserve_credentials() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    assert_eq!(task::set_current_gid(1001), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.gid, cred.egid, cred.sgid, cred.fsgid),
        (1001, 1001, 1001, 1001)
    );

    assert_eq!(task::set_current_uid(1000), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.uid, cred.euid, cred.suid, cred.fsuid),
        (1000, 1000, 1000, 1000)
    );
    assert_eq!((cred.caps, cred.cap_permitted, cred.cap_ambient), (0, 0, 0));

    assert_eq!(
        task::set_current_uid(0),
        Err(task::CredentialError::PermissionDenied)
    );
    assert_eq!(task::current_cred().unwrap().uid, 1000);
    assert_eq!(task::set_current_uid(1000), Ok(()));
    assert_eq!(
        task::set_current_uid(u32::MAX),
        Err(task::CredentialError::InvalidId)
    );
    assert_eq!(task::current_cred().unwrap().uid, 1000);

    assert_eq!(
        task::set_current_gid(0),
        Err(task::CredentialError::PermissionDenied)
    );
    assert_eq!(task::current_cred().unwrap().gid, 1001);
}

#[test]
fn unprivileged_saved_id_selection_and_failure_atomicity() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    {
        let mut task = task::current_task_mut().unwrap();
        task.cred.uid = 100;
        task.cred.euid = 200;
        task.cred.suid = 300;
        task.cred.fsuid = 200;
        task.cred.gid = 400;
        task.cred.egid = 500;
        task.cred.sgid = 600;
        task.cred.fsgid = 500;
        task.cred.caps = 0;
        task.cred.cap_permitted = 0;
        task.cred.cap_ambient = 0;
    }

    assert_eq!(task::set_current_uid(300), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.uid, cred.euid, cred.suid, cred.fsuid),
        (100, 300, 300, 300)
    );

    assert_eq!(
        task::set_current_uid(200),
        Err(task::CredentialError::PermissionDenied)
    );
    let after = task::current_cred().unwrap();
    assert_eq!(
        (after.uid, after.euid, after.suid, after.fsuid),
        (100, 300, 300, 300)
    );

    assert_eq!(task::set_current_gid(600), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.gid, cred.egid, cred.sgid, cred.fsgid),
        (400, 600, 600, 600)
    );
    assert_eq!(
        task::set_current_gid(500),
        Err(task::CredentialError::PermissionDenied)
    );
    let after = task::current_cred().unwrap();
    assert_eq!(
        (after.gid, after.egid, after.sgid, after.fsgid),
        (400, 600, 600, 600)
    );
}

#[test]
fn init_cred_has_exact_full_set_and_pool_slots_fail_closed() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    assert_eq!(task::task_mut(0).cred.caps, 0);
    assert_eq!(task::task_mut(0).cred.cap_permitted, 0);

    task::create_init_task().unwrap();
    let cred = task::current_cred().unwrap();
    assert_eq!(cred.caps, task::CAP_FULL_SET);
    assert_eq!(cred.cap_permitted, task::CAP_FULL_SET);
    assert_eq!(cred.caps & !task::CAP_VALID_MASK, 0);
}

#[test]
fn setresuid_split_saved_and_denied_transitions() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();

    assert_eq!(task::set_current_resuid(0, 100, 200), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.uid, cred.euid, cred.suid, cred.fsuid),
        (0, 100, 200, 100)
    );
    assert_eq!((cred.caps, cred.cap_permitted), (0, task::CAP_FULL_SET));

    assert_eq!(task::set_current_resuid(u32::MAX, 0, u32::MAX), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!((cred.uid, cred.euid, cred.suid, cred.fsuid), (0, 0, 200, 0));
    assert_eq!(cred.caps, task::CAP_FULL_SET);

    assert_eq!(task::set_current_resuid(100, 200, 300), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.uid, cred.euid, cred.suid, cred.fsuid),
        (100, 200, 300, 200)
    );
    assert_eq!((cred.caps, cred.cap_permitted, cred.cap_ambient), (0, 0, 0));

    assert_eq!(task::set_current_resuid(u32::MAX, 300, u32::MAX), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.uid, cred.euid, cred.suid, cred.fsuid),
        (100, 300, 300, 300)
    );

    for (ruid, euid, suid) in [
        (200, u32::MAX, u32::MAX),
        (u32::MAX, 400, u32::MAX),
        (u32::MAX, u32::MAX, 400),
    ] {
        assert_eq!(
            task::set_current_resuid(ruid, euid, suid),
            Err(task::CredentialError::PermissionDenied)
        );
        let after = task::current_cred().unwrap();
        assert_eq!(
            (after.uid, after.euid, after.suid, after.fsuid),
            (100, 300, 300, 300)
        );
    }

    assert_eq!(task::set_current_resuid(u32::MAX, 300, u32::MAX), Ok(()));
    assert_eq!(
        task::set_current_resuid(u32::MAX, u32::MAX, u32::MAX),
        Ok(())
    );
    assert_eq!(task::set_current_resuid(300, u32::MAX, u32::MAX), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.uid, cred.euid, cred.suid, cred.fsuid),
        (300, 300, 300, 300)
    );

    assert_eq!(
        task::set_current_resuid(0, u32::MAX, u32::MAX),
        Err(task::CredentialError::PermissionDenied)
    );
    let after = task::current_cred().unwrap();
    assert_eq!(
        (after.uid, after.euid, after.suid, after.fsuid),
        (300, 300, 300, 300)
    );
}

#[test]
fn setresgid_split_saved_and_denied_transitions() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();

    assert_eq!(task::set_current_resgid(0, 100, 200), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.gid, cred.egid, cred.sgid, cred.fsgid),
        (0, 100, 200, 100)
    );
    assert_eq!(cred.caps, task::CAP_FULL_SET);

    assert_eq!(task::set_current_resgid(u32::MAX, 0, u32::MAX), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!((cred.gid, cred.egid, cred.sgid, cred.fsgid), (0, 0, 200, 0));
    assert_eq!(cred.caps, task::CAP_FULL_SET);

    assert_eq!(task::set_current_resgid(100, 200, 300), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.gid, cred.egid, cred.sgid, cred.fsgid),
        (100, 200, 300, 200)
    );
    assert_eq!(cred.caps, task::CAP_FULL_SET);

    assert_eq!(task::set_current_uid(1000), Ok(()));
    assert_eq!(task::current_cred().unwrap().caps, 0);
    assert_eq!(task::set_current_resgid(u32::MAX, 300, u32::MAX), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.gid, cred.egid, cred.sgid, cred.fsgid),
        (100, 300, 300, 300)
    );
    assert_eq!(cred.caps, 0);

    for (rgid, egid, sgid) in [
        (200, u32::MAX, u32::MAX),
        (u32::MAX, 400, u32::MAX),
        (u32::MAX, u32::MAX, 400),
    ] {
        assert_eq!(
            task::set_current_resgid(rgid, egid, sgid),
            Err(task::CredentialError::PermissionDenied)
        );
        let after = task::current_cred().unwrap();
        assert_eq!(
            (after.gid, after.egid, after.sgid, after.fsgid),
            (100, 300, 300, 300)
        );
    }

    assert_eq!(task::set_current_resgid(u32::MAX, 300, u32::MAX), Ok(()));
    assert_eq!(
        task::set_current_resgid(u32::MAX, u32::MAX, u32::MAX),
        Ok(())
    );
    assert_eq!(task::set_current_resgid(300, u32::MAX, u32::MAX), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.gid, cred.egid, cred.sgid, cred.fsgid),
        (300, 300, 300, 300)
    );

    assert_eq!(
        task::set_current_resgid(0, u32::MAX, u32::MAX),
        Err(task::CredentialError::PermissionDenied)
    );
    let after = task::current_cred().unwrap();
    assert_eq!(
        (after.gid, after.egid, after.sgid, after.fsgid),
        (300, 300, 300, 300)
    );
}

#[test]
fn setfs_capability_mask_and_previous_ids() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();

    assert_eq!(task::set_current_fsuid(1000), Ok(0));
    let cred = task::current_cred().unwrap();
    assert_eq!(cred.fsuid, 1000);
    assert_eq!(cred.caps, task::CAP_FULL_SET & !task::CAP_FS_SET);
    assert_eq!(cred.cap_permitted, task::CAP_FULL_SET);

    assert_eq!(task::set_current_fsuid(0), Ok(1000));
    let cred = task::current_cred().unwrap();
    assert_eq!(cred.fsuid, 0);
    assert_eq!(cred.caps, task::CAP_FULL_SET);
    assert_eq!(task::set_current_fsuid(u32::MAX), Ok(0));

    assert_eq!(task::set_current_fsgid(1000), Ok(0));
    let cred = task::current_cred().unwrap();
    assert_eq!(cred.fsgid, 1000);
    assert_eq!(cred.caps, task::CAP_FULL_SET);
    assert_eq!(task::set_current_fsgid(0), Ok(1000));
    let cred = task::current_cred().unwrap();
    assert_eq!(cred.fsgid, 0);
    assert_eq!(cred.caps, task::CAP_FULL_SET);
    assert_eq!(task::set_current_fsgid(u32::MAX), Ok(0));
}

#[test]
fn setfs_unprivileged_saved_real_and_denied() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    {
        let mut task = task::current_task_mut().unwrap();
        task.cred.uid = 100;
        task.cred.euid = 200;
        task.cred.suid = 300;
        task.cred.fsuid = 200;
        task.cred.gid = 400;
        task.cred.egid = 500;
        task.cred.sgid = 600;
        task.cred.fsgid = 500;
        task.cred.caps = 0;
        task.cred.cap_permitted = 0;
        task.cred.cap_ambient = 0;
    }

    assert_eq!(task::set_current_fsuid(300), Ok(200));
    assert_eq!(task::set_current_fsuid(100), Ok(300));
    assert_eq!(task::set_current_fsuid(200), Ok(100));
    assert_eq!(task::set_current_fsuid(400), Ok(200));
    assert_eq!(task::set_current_fsuid(u32::MAX), Ok(200));
    assert_eq!(task::current_cred().unwrap().fsuid, 200);

    assert_eq!(task::set_current_fsgid(600), Ok(500));
    assert_eq!(task::set_current_fsgid(400), Ok(600));
    assert_eq!(task::set_current_fsgid(500), Ok(400));
    assert_eq!(task::set_current_fsgid(700), Ok(500));
    assert_eq!(task::set_current_fsgid(u32::MAX), Ok(500));
    assert_eq!(task::current_cred().unwrap().fsgid, 500);
}

#[test]
fn setregid_saved_real_and_atomic_denials() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();

    assert_eq!(task::set_current_regid(100, 200), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.gid, cred.egid, cred.sgid, cred.fsgid),
        (100, 200, 200, 200)
    );
    assert_eq!(cred.caps, task::CAP_FULL_SET);

    assert_eq!(task::set_current_regid(u32::MAX, 300), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.gid, cred.egid, cred.sgid, cred.fsgid),
        (100, 300, 300, 300)
    );
    assert_eq!(cred.caps, task::CAP_FULL_SET);

    assert_eq!(task::set_current_uid(1000), Ok(()));
    assert_eq!(task::current_cred().unwrap().caps, 0);
    assert_eq!(task::set_current_regid(u32::MAX, 300), Ok(()));
    assert_eq!(task::set_current_regid(100, u32::MAX), Ok(()));
    assert_eq!(
        task::set_current_regid(200, u32::MAX),
        Err(task::CredentialError::PermissionDenied)
    );
    assert_eq!(
        task::set_current_regid(u32::MAX, 400),
        Err(task::CredentialError::PermissionDenied)
    );

    assert_eq!(task::set_current_regid(u32::MAX, 100), Ok(()));
    let cred = task::current_cred().unwrap();
    assert_eq!(
        (cred.gid, cred.egid, cred.sgid, cred.fsgid),
        (100, 100, 300, 100)
    );

    assert_eq!(
        task::set_current_regid(300, u32::MAX),
        Err(task::CredentialError::PermissionDenied)
    );
    assert_eq!(
        task::set_current_regid(100, 200),
        Err(task::CredentialError::PermissionDenied)
    );
    let after = task::current_cred().unwrap();
    assert_eq!(
        (after.gid, after.egid, after.sgid, after.fsgid),
        (100, 100, 300, 100)
    );

    assert_eq!(task::set_current_regid(u32::MAX, u32::MAX), Ok(()));
    let after = task::current_cred().unwrap();
    assert_eq!(
        (after.gid, after.egid, after.sgid, after.fsgid),
        (100, 100, 300, 100)
    );
}
