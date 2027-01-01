// SPDX-License-Identifier: GPL-2.0-only

#[test]
fn accounting_initialization_requires_a_booted_task_pool() {
    assert_eq!(task::nr_tasks(), 0);
    assert_eq!(
        task::init_current_cpu_accounting(0),
        Err(task::InitTaskError::NotCreated)
    );
    assert!(!task::cpu_accounting_active());
}
