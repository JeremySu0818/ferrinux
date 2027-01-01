// SPDX-License-Identifier: GPL-2.0-only
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Mutex;

use task::credential::{self, PreparedCreds, UcountRlimitType, PF_NPROC_EXCEEDED};
use task::CredentialError;

static TEST_LOCK: Mutex<()> = Mutex::new(());

thread_local! {
    static FAIL_ALLOCATION: Cell<bool> = const { Cell::new(false) };
}

struct FailAllocation;

#[global_allocator]
static ALLOCATOR: FailAllocation = FailAllocation;

unsafe impl GlobalAlloc for FailAllocation {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if FAIL_ALLOCATION.with(|fail| fail.get()) {
            core::ptr::null_mut()
        } else {
            // SAFETY: the system allocator receives the original layout.
            unsafe { System.alloc(layout) }
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the pointer and layout came from the system allocator.
        unsafe { System.dealloc(ptr, layout) }
    }
}

struct FailNextAllocation;

impl FailNextAllocation {
    fn arm() -> Self {
        FAIL_ALLOCATION.with(|fail| fail.set(true));
        Self
    }
}

impl Drop for FailNextAllocation {
    fn drop(&mut self) {
        FAIL_ALLOCATION.with(|fail| fail.set(false));
    }
}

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
fn posix_timer_allocation_failure_leaves_the_first_id_available() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let mut current = task::current_task_mut().unwrap();
    let timers = current.posix_timers_mut();

    let failed = {
        let _failure = FailNextAllocation::arm();
        timers.alloc(task::CpuClockClass::Sched)
    };

    assert_eq!(failed, None);
    assert_eq!(timers.class(0), None);
    assert_eq!(timers.alloc(task::CpuClockClass::Prof), Some(0));
    assert_eq!(timers.class(0), Some(task::CpuClockClass::Prof));
}

fn overlimit_prepared() -> PreparedCreds {
    let mut prepared = credential::prepare_creds().unwrap();
    prepared.cred_mut().uid = 1000;
    prepared.set_user().unwrap();
    prepared.set_cred_ucounts().unwrap();
    credential::inc_rlimit_ucounts(prepared.ucount_handle(), UcountRlimitType::NProc, 1);
    prepared
}

#[test]
fn set_user_allocation_failure_is_again_and_atomic() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let before = task::current_cred().unwrap();
    let (root_user, root_ucounts) = current_handles();
    let mut prepared = credential::prepare_creds().unwrap();
    prepared.cred_mut().uid = 1000;

    let result = {
        let _failure = FailNextAllocation::arm();
        prepared.set_user()
    };

    assert_eq!(result, Err(CredentialError::Again));
    assert_eq!(task::current_cred().unwrap(), before);
    assert_eq!(credential::user_refcount(root_user), Some(2));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(2));
    drop(prepared);
    assert_eq!(credential::user_refcount(root_user), Some(1));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(1));
}

#[test]
fn set_cred_ucounts_allocation_failure_is_again_and_atomic() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let before = task::current_cred().unwrap();
    let (root_user, root_ucounts) = current_handles();
    let mut prepared = credential::prepare_creds().unwrap();
    prepared.cred_mut().uid = 1000;
    prepared.set_user().unwrap();

    let result = {
        let _failure = FailNextAllocation::arm();
        prepared.set_cred_ucounts()
    };

    assert_eq!(result, Err(CredentialError::Again));
    assert_eq!(task::current_cred().unwrap(), before);
    assert_eq!(credential::user_refcount(root_user), Some(1));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(2));
    drop(prepared);
    assert_eq!(credential::user_refcount(root_user), Some(1));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(1));
    assert_eq!(credential::registry_len(), (1, 1));
}

#[test]
fn same_ucount_reuid_does_not_require_nproc_producer() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let before = task::current_cred().unwrap();
    assert_eq!(credential::set_current_reuid(u32::MAX, u32::MAX), Ok(()));
    assert_eq!(task::current_cred().unwrap(), before);
}

#[test]
fn uid_change_requires_nproc_producer() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let before = task::current_cred().unwrap();
    let (root_user, root_ucounts) = current_handles();
    assert_eq!(task::set_current_uid(1000), Err(CredentialError::Again));
    assert_eq!(task::current_cred().unwrap(), before);
    assert_eq!(credential::user_refcount(root_user), Some(1));
    assert_eq!(credential::ucount_refcount(root_ucounts), Some(1));
}

#[test]
fn setuid_updates_nproc_flag_from_destination_counter() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_with_nproc(0);
    let outer = overlimit_prepared();
    assert_eq!(task::set_current_uid(1000), Ok(()));
    assert_ne!(task::current().flags() & PF_NPROC_EXCEEDED, 0);
    drop(outer);
}

#[test]
fn setresuid_updates_nproc_flag_from_destination_counter() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_with_nproc(0);
    let outer = overlimit_prepared();
    assert_eq!(task::set_current_resuid(1000, u32::MAX, u32::MAX), Ok(()));
    assert_ne!(task::current().flags() & PF_NPROC_EXCEEDED, 0);
    drop(outer);
}

#[test]
fn pool_slots_do_not_publish_credentials() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    task::set_current(0);
    assert!(matches!(
        task::current_cred(),
        Err(task::InitTaskError::NotCreated)
    ));
    assert_eq!(
        task::set_current_uid(1000),
        Err(CredentialError::NotCreated)
    );
    assert!(matches!(
        credential::prepare_creds(),
        Err(CredentialError::NotCreated)
    ));
    task::set_current(task::NUM_TASKS);
}

#[test]
fn security_fixup_uses_current_securebits_not_prepared_override() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    boot_init();
    let old = task::current_cred().unwrap();
    let mut prepared = credential::prepare_creds().unwrap();
    prepared.cred_mut().uid = 1000;
    prepared.cred_mut().euid = 1000;
    prepared.cred_mut().suid = 1000;
    prepared.cred_mut().fsuid = 1000;
    prepared.cred_mut().securebits = credential::SECBIT_KEEP_CAPS;

    let rc = credential::security_task_fix_setuid(
        None,
        prepared.cred_mut(),
        &old,
        credential::LSM_SETID_RE,
    );

    assert_eq!(rc, 0);
    assert_eq!(prepared.cred().cap_permitted, 0);
    assert_eq!(prepared.cred().caps, 0);
    assert_eq!(prepared.cred().cap_ambient, 0);
}
