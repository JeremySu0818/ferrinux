// SPDX-License-Identifier: GPL-2.0-only
//! Two-CPU current_task identity regression. The mock backend is the host
//! counterpart of the payload's embedded per-CPU pointer array; it never
//! dereferences a task pointer while resolving identity.

use std::sync::Once;

static REGISTER: Once = Once::new();
static mut MOCK_CURRENT: [*mut task::Task; 4] = [core::ptr::null_mut(); 4];

fn mock_slot(cpu: usize) -> *mut *mut task::Task {
    // SAFETY: the test owns this static array and only accesses the four
    // possible-CPU slots. Raw pointer arithmetic avoids creating a mutable
    // reference to the static while the backend may be reading it.
    unsafe {
        core::ptr::addr_of_mut!(MOCK_CURRENT)
            .cast::<*mut task::Task>()
            .add(cpu)
    }
}

fn mock_get(cpu: usize) -> usize {
    // SAFETY: each slot contains either null or a stable task-slot address
    // published by the test producer. Identity lookup does not dereference it.
    let ptr = unsafe { mock_slot(cpu).read() };
    task::id_from_task_ptr(ptr).unwrap_or(usize::MAX)
}

fn mock_set(id: usize, cpu: usize) {
    let ptr = task::task_ptr(id);
    // SAFETY: the test supplies a validated task ID and one of the four owned
    // mock slots. This is the host counterpart of the x86 publication helper.
    unsafe { mock_slot(cpu).write(ptr) };
}

static BACKEND: task::CurrentTaskBackend = task::CurrentTaskBackend { get: mock_get };

#[test]
fn per_cpu_current_task_preserves_identity_and_fails_closed() {
    REGISTER.call_once(|| task::install_current_task_backend(&BACKEND));
    for cpu in 0..4 {
        // SAFETY: this test is the sole user of the mock array in its test
        // process and starts from a clean boot.
        unsafe { mock_slot(cpu).write(core::ptr::null_mut()) };
    }

    task::boot_task_pool(2);
    mock_set(0, 0);
    task::create_init_task().unwrap();
    // The x86 init producer publishes only after the task object is complete.
    mock_set(task::NUM_TASKS, 0);
    assert_eq!(task::current().pid, 1);
    assert_eq!(task::current_cpu(), 0);
    assert_eq!(mock_get(0), task::NUM_TASKS);

    // Select the execution metadata first, then perform the explicit x86
    // destination publication. This tests independent per-CPU identities; it
    // does not claim that the metadata helper is a complete scheduler switch.
    task::set_current_on_cpu(0, 1);
    mock_set(0, 1);
    assert_eq!(task::current().pid, 0);
    assert_eq!(task::current_cpu(), 1);
    assert_eq!(mock_get(0), task::NUM_TASKS);
    assert_eq!(mock_get(1), 0);

    // Change only the per-CPU publication. A reader must observe this new
    // identity instead of the stale global shadow selector.
    unsafe { mock_slot(1).write(task::task_ptr(task::NUM_TASKS)) };
    assert_eq!(task::cur_id(), task::NUM_TASKS);
    assert_eq!(task::current().pid, 1);

    // A null/unknown per-CPU pointer is not silently converted into a valid
    // task. The checked current-task entry fails closed and can be retried.
    unsafe { mock_slot(1).write(core::ptr::null_mut()) };
    assert!(matches!(
        task::try_current(),
        Err(task::InitTaskError::NotCreated)
    ));

    task::set_current_on_cpu(0, 1);
    mock_set(0, 1);
    assert_eq!(task::current().pid, 0);
    task::set_current_on_cpu(task::NUM_TASKS, 0);
    mock_set(task::NUM_TASKS, 0);
    assert_eq!(task::current().pid, 1);
    assert_eq!(mock_get(0), task::NUM_TASKS);
    assert_eq!(mock_get(1), 0);
}
