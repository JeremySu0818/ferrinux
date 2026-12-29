// SPDX-License-Identifier: GPL-2.0-only
use rcu::gp::{boot_smp_cpus_if_needed, gp_state, rcu_data_cpus, DEFER_QS_IDLE, DEFER_QS_PENDING};
use rcu::{RcuDataCell, RcuDataRef};

fn handle(rdp: &RcuDataCell) -> RcuDataRef {
    // SAFETY: the shared bank guard keeps the cell stable and serialized for
    // the complete operation.
    unsafe { rdp.handle() }
}
use std::sync::{mpsc, Mutex};
use std::time::Duration;

static TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn ap_startup_waits_for_reader_cleanup_and_gp_progress() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
    boot_smp_cpus_if_needed(0b0101);
    task::set_current_on_cpu(0, 0);
    task::rcu_read_lock();
    {
        let mut task = task::current();
        task.special_set(0x0100);
    }
    {
        let cpus = rcu_data_cpus();
        let mut rdp0 = handle(&cpus[0]);
        let mut rdp2 = handle(&cpus[2]);
        rdp0.defer_qs_pending = DEFER_QS_PENDING;
        rdp2.defer_qs_pending = DEFER_QS_PENDING;
    }

    // Keep the boot initializer and reader unlock contending for the same
    // model node until both have entered. The reader must not panic after
    // changing its nesting, and the AP must still publish CPU 1.
    let held = gp_state();
    let (reader_tx, reader_rx) = mpsc::channel();
    let ap = std::thread::spawn(|| boot_smp_cpus_if_needed(0b0010));
    let reader = std::thread::spawn(move || {
        reader_tx.send(()).unwrap();
        task::rcu_read_unlock_on_cpu(0);
    });
    reader_rx.recv().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    drop(held);
    ap.join().unwrap();
    reader.join().unwrap();

    assert_eq!(task::current().rcu_read_lock_nesting, 0);
    assert_eq!(task::current().special_s(), 0);
    {
        let gp = gp_state();
        assert_eq!(gp.node.qsmaskinitnext, 0b0111);
        assert_eq!(gp.state.n_online_cpus, 3);
    }
    {
        let cpus = rcu_data_cpus();
        assert_eq!(cpus[0].defer_qs_pending, DEFER_QS_IDLE);
        assert_eq!(cpus[1].defer_qs_pending, DEFER_QS_IDLE);
        assert_eq!(cpus[2].defer_qs_pending, DEFER_QS_PENDING);
    }

    // The caller and GP thread use distinct per-CPU slots. Once the reader
    // has exited, the pending GP must be able to make progress.
    let mut wait = None;
    assert_eq!(
        task::try_poll_grace_period_on_cpu(&mut wait, 1, 0),
        Ok(true)
    );
    assert!(wait.is_none());
    assert!(!gp_state().preempt_has_tasks());
}

#[test]
fn blocked_reader_cleanup_races_ap_startup() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
    boot_smp_cpus_if_needed(0b0001);
    task::set_current_on_cpu(0, 0);
    task::rcu_read_lock();
    let mut wait = None;
    assert_eq!(
        task::try_poll_grace_period_on_cpu(&mut wait, 0, 0),
        Ok(false)
    );
    assert!(task::current().special_bits().blocked != 0);
    assert!(task::current().rcu_blocked_node.is_some());

    let held = rcu_data_cpus();
    let ap = std::thread::spawn(|| boot_smp_cpus_if_needed(0b0010));
    let reader = std::thread::spawn(|| task::rcu_read_unlock_on_cpu(0));
    std::thread::sleep(Duration::from_millis(100));
    drop(held);
    ap.join().unwrap();
    reader.join().unwrap();

    assert_eq!(task::current().rcu_read_lock_nesting, 0);
    assert_eq!(task::current().special_s(), 0);
    assert!(task::current().rcu_blocked_node.is_none());
    assert!(!gp_state().preempt_has_tasks());
    assert_eq!(gp_state().node.qsmaskinitnext, 0b0011);

    // Retain the original target across the blocked interval, then finish
    // the GP with the caller on CPU 1 and the GP thread on CPU 0.
    assert!(wait.is_some());
    assert_eq!(
        task::try_poll_grace_period_on_cpu(&mut wait, 1, 0),
        Ok(true)
    );
    assert!(wait.is_none());
}
