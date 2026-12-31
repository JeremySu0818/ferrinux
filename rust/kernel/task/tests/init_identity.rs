// SPDX-License-Identifier: GPL-2.0-only
use std::sync::Mutex;

static TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn init_creation_and_exec_publish_pid_and_comm() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    assert_eq!(task::nr_tasks(), 1);
    assert_eq!(task::task_count(), 1);
    assert_eq!(
        task::current_userspace_identity(),
        Err(task::InitTaskError::NotCreated)
    );
    assert_eq!(
        task::exec_init_task(b"/init"),
        Err(task::InitTaskError::NotCreated)
    );

    let created = task::create_init_task().unwrap();
    assert_eq!(created.pid, 1);
    assert_eq!(created.comm_bytes(), b"swapper");
    assert_eq!(task::cur_id(), task::NUM_TASKS);
    assert_eq!(task::current().pid, 1);
    assert_eq!(task::task_count(), 2);
    assert_eq!(task::task_cpu(task::NUM_TASKS), 0);
    assert_eq!(
        task::create_init_task(),
        Err(task::InitTaskError::AlreadyCreated)
    );

    let executed = task::exec_init_task(b"/init").unwrap();
    assert_eq!(executed.pid, 1);
    assert_eq!(executed.comm_bytes(), b"init");
    assert_eq!(
        executed.comm,
        [b'i', b'n', b'i', b't', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(task::current_userspace_identity(), Ok(executed));
    assert_eq!(task::current().identity(), executed);

    // This snapshot is init-specific; switching the RCU current slot must not
    // turn it into an idle-task identity.
    task::set_current(0);
    assert_eq!(task::current_userspace_identity(), Ok(executed));
    assert_eq!(task::current().pid, 0);
    task::set_current(task::NUM_TASKS);

    task::rcu_read_lock();
    assert_eq!(task::current().rcu_read_lock_nesting, 1);
    assert_eq!(task::task_mut(task::NUM_TASKS).rcu_read_lock_nesting, 1);
    task::rcu_read_unlock();
    assert_eq!(task::current().rcu_read_lock_nesting, 0);
}

#[test]
fn exec_comm_uses_c_basename_and_zero_padding() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    task::create_init_task().unwrap();

    let long = task::exec_init_task(b"/tmp/abcdefghijklmnopqrstuvwxyz").unwrap();
    assert_eq!(long.comm_bytes(), b"abcdefghijklmno");
    assert_eq!(long.comm[15], 0);

    let embedded_nul = task::exec_init_task(b"/one/two\0/ignored").unwrap();
    assert_eq!(embedded_nul.comm_bytes(), b"two");

    let plain = task::exec_init_task(b"plain").unwrap();
    assert_eq!(plain.comm_bytes(), b"plain");

    let empty = task::exec_init_task(b"/").unwrap();
    assert_eq!(empty.comm_bytes(), b"");
    assert_eq!(empty.comm, [0; task::TASK_COMM_LEN]);
}

#[test]
fn iopl_level_is_preserved_by_exec_identity_update() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    task::create_init_task().unwrap();
    {
        let mut current = task::current_task_mut().unwrap();
        current.set_iopl_emul(3);
        assert_eq!(current.iopl_emul(), 3);
    }
    task::exec_init_task(b"/init").unwrap();
    assert_eq!(task::current().iopl_emul(), 3);
}

#[test]
fn reboot_invalidates_userspace_identity() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    task::create_init_task().unwrap();
    task::exec_init_task(b"/init").unwrap();
    assert!(task::current_userspace_identity().is_ok());

    task::boot_task_pool(1);
    assert_eq!(
        task::current_userspace_identity(),
        Err(task::InitTaskError::NotCreated)
    );
    assert_eq!(
        task::exec_init_task(b"/init"),
        Err(task::InitTaskError::NotCreated)
    );
    assert_eq!(task::create_init_task().unwrap().pid, 1);
}
