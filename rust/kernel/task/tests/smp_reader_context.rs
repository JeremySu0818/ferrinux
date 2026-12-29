// SPDX-License-Identifier: GPL-2.0-only
use rcu::gp::{boot_smp_cpus_if_needed, gp_state, rcu_data_cpus, RCU_GP_FLAG_INIT};
use rcu::{RcuDataCell, RcuDataRef};

fn handle(rdp: &RcuDataCell) -> RcuDataRef {
    // SAFETY: the shared bank guard keeps the cell stable and serialized for
    // the complete operation.
    unsafe { rdp.handle() }
}

static GP: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn remote_reader_cannot_be_hidden_by_caller_qs_schedule() {
    let _guard = GP.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    gp_state().reset_scenario();
    {
        let cpus = rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: scenario reset abandons every previous callback and reader.
            unsafe {
                rdp.reset();
            }
        }
    }
    boot_smp_cpus_if_needed(0b0111);
    {
        let mut gp = gp_state();
        let cpus = rcu_data_cpus();
        gp.node.qsmaskinit = 0b0111;
        gp.state.gp_flags = RCU_GP_FLAG_INIT;
        assert!(gp.gp_init(handle(&cpus[0])));
        gp.quiesce_cpu(handle(&cpus[1]));
        gp.quiesce_cpu(handle(&cpus[1]));
        std::println!(
            "before reader: gp_seq={} node_seq={} qsmask={} gp_tasks={:?}",
            gp.state.gp_seq,
            gp.node.gp_seq,
            gp.node.qsmask,
            gp.node.gp_tasks
        );
    }
    task::set_current_on_cpu(0, 2);
    task::rcu_read_lock();
    let mut wait = Some(rcu::rcu_seq_snap(0));
    let completed = task::poll_grace_period_on_cpu(&mut wait, 1, 0);
    {
        let gp = gp_state();
        let task = task::current();
        std::println!(
            "after poll: completed={completed} wait={wait:?} gp_seq={} node_seq={} qsmask={} gp_tasks={:?} nesting={} blocked={}",
            gp.state.gp_seq,
            gp.node.gp_seq,
            gp.node.qsmask,
            gp.node.gp_tasks,
            task.rcu_read_lock_nesting,
            task.special_bits().blocked
        );
    }
    assert!(
        !completed,
        "an active remote reader must keep the GP pending"
    );

    task::rcu_read_unlock();
    assert_eq!(task::current().rcu_read_lock_nesting, 0);
    let completed = task::poll_grace_period_on_cpu(&mut wait, 1, 0);
    assert!(
        completed,
        "the unlocked reader must not block a later retry"
    );
    assert!(wait.is_none());
    assert!(!gp_state().preempt_has_tasks());
}

#[test]
fn invalid_reader_cpu_is_rejected_before_any_context_switch() {
    let _guard = GP.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(2);
    gp_state().reset_scenario();
    {
        let cpus = rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: scenario reset abandons every previous callback and reader.
            unsafe {
                rdp.reset();
            }
        }
    }
    boot_smp_cpus_if_needed(0b0011);
    task::set_current_on_cpu(0, 0);
    task::rcu_read_lock();
    task::set_current_on_cpu(1, 2);
    task::rcu_read_lock();
    let mut wait = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        task::poll_grace_period_on_cpu(&mut wait, 1, 0);
    }));
    assert!(result.is_err());
    assert!(wait.is_none());
    {
        let gp = gp_state();
        assert_eq!(gp.state.gp_seq, 0);
        assert_eq!(gp.node.qsmaskinitnext, 0b0011);
        assert!(gp.node.gp_tasks.is_none());
    }
    {
        let first = task::task_mut(0);
        assert_eq!(first.rcu_read_lock_nesting, 1);
        assert_eq!(first.special_bits().blocked, 0);
        assert!(first.rcu_blocked_node.is_none());
        assert_eq!(first.rcu_node_entry.next, first.rcu_node_entry.prev);
    }
    assert_eq!(task::task_mut(1).rcu_read_lock_nesting, 1);
}

#[test]
fn active_task_cpu_change_requires_a_context_switch() {
    let _guard = GP.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    task::set_current_on_cpu(0, 0);
    task::rcu_read_lock();
    assert!(
        std::panic::catch_unwind(|| task::set_task_cpu(0, 1)).is_err(),
        "an active reader cannot be reassigned without context switch"
    );
    assert!(
        std::panic::catch_unwind(|| task::set_current_on_cpu(0, 1)).is_err(),
        "the current-task entry must enforce the same boundary"
    );
    assert_eq!(task::task_cpu(0), 0);
    assert_eq!(task::current().rcu_read_lock_nesting, 1);
    assert_eq!(task::current().special_bits().blocked, 0);
}
