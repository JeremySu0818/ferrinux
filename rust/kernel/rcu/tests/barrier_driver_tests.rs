// SPDX-License-Identifier: GPL-2.0-only
//! Serialized `rcu_barrier` driver regressions.

use core::ptr;
use rcu::gp::Machine;
use rcu::{call_rcu, RcuDataCell, RcuDataRef, RcuHead, DEFAULT_RCU_BLIMIT};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

static CALLS: AtomicUsize = AtomicUsize::new(0);
static TEST_LOCK: Mutex<()> = Mutex::new(());

fn head() -> Box<RcuHead> {
    Box::new(RcuHead {
        next: ptr::null_mut(),
        func: None,
    })
}

fn cb(_head: *mut RcuHead) {
    CALLS.fetch_add(1, Ordering::SeqCst);
}

fn handle(rdp: &RcuDataCell) -> RcuDataRef {
    // SAFETY: each fixture keeps its cells at stable addresses and serializes
    // all handle use for the duration of the test.
    unsafe { rdp.handle() }
}

fn boot(gp: &mut Machine, cpus: &[RcuDataCell]) {
    gp.reset_scenario();
    gp.boot_gp(cpus.len());
    for (cpu, rdp) in cpus.iter().enumerate() {
        let mut rdp = handle(rdp);
        rdp.mynode_is_root = true;
        rdp.grpmask = 1u64 << cpu;
        rdp.beenonline = true;
        rdp.cpu_started = true;
        rdp.cpu_no_qs_norm = true;
        rdp.iw_gp_seq = rdp.gp_seq.wrapping_sub(1);
        rdp.blimit = DEFAULT_RCU_BLIMIT;
        rdp.cblist.init();
    }
}

fn drive(
    gp: &mut Machine,
    cpus: &[RcuDataCell],
    tasks: &mut [&mut task::Task],
    caller_cpu: usize,
    gp_cpu: usize,
) -> Result<(), rcu::gp::RcuBarrierError> {
    // SAFETY: the test keeps every per-CPU cell and task link at a stable
    // address and all callback heads alive and exclusively owned.
    unsafe { gp.rcu_barrier_drive(cpus, tasks, caller_cpu, gp_cpu) }
}

#[test]
fn empty_barrier_does_not_invent_grace_period() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut gp = Machine::new();
    let cpus = [RcuDataCell::zeroed(), RcuDataCell::zeroed()];
    boot(&mut gp, &cpus);
    let mut task0 = task::Task::new();
    let mut task1 = task::Task::new();
    let mut tasks = [&mut task0, &mut task1];
    let before = gp.state.gp_seq;

    assert_eq!(drive(&mut gp, &cpus, &mut tasks, 0, 0), Ok(()));
    assert_eq!(gp.state.gp_seq, before);
    assert_eq!(gp.state.barrier_sequence, 4);
    assert_eq!(gp.barrier_cpu_count(), 0);
    assert!(gp.barrier_completion());
    assert!(cpus.iter().all(|rdp| rdp.barrier_seq_snap == 4));
}

#[test]
fn pending_callback_drives_through_gp_and_completes() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut gp = Machine::new();
    let cpus = [RcuDataCell::zeroed(), RcuDataCell::zeroed()];
    boot(&mut gp, &cpus);
    let mut task0 = task::Task::new();
    let mut task1 = task::Task::new();
    let mut tasks = [&mut task0, &mut task1];
    let mut callback = head();
    CALLS.store(0, Ordering::SeqCst);
    unsafe {
        call_rcu(
            handle(&cpus[0]),
            &mut *callback,
            Some(cb),
            true,
            true,
            &mut gp,
        );
    }

    assert_eq!(drive(&mut gp, &cpus, &mut tasks, 0, 0), Ok(()));
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(gp.state.barrier_sequence, 4);
    assert!(gp.barrier_completion());
    assert!(cpus.iter().all(|rdp| rdp.cblist.n_cbs() == 0));
    assert!(cpus.iter().all(|rdp| rdp.barrier_seq_snap == 4));
}

#[test]
fn offline_callback_is_drained_by_blocking_barrier() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut gp = Machine::new();
    let cpus = [RcuDataCell::zeroed(), RcuDataCell::zeroed()];
    boot(&mut gp, &cpus);
    gp.state.gp_seq = 12;
    gp.state.gp_state = rcu::gp::RCU_GP_DOING_FQS;
    gp.node.gp_seq = 12;
    gp.node.qsmask = 0b10;

    let mut callback = head();
    CALLS.store(0, Ordering::SeqCst);
    unsafe {
        call_rcu(
            handle(&cpus[1]),
            &mut *callback,
            Some(cb),
            true,
            true,
            &mut gp,
        );
        gp.rcutree_report_cpu_dead(&cpus, 1, &mut task::Task::new());
    }
    assert!(!cpus[1].cpu_started);
    assert_eq!(gp.node.qsmaskinitnext & 0b10, 0);

    let mut task0 = task::Task::new();
    let mut task1 = task::Task::new();
    let mut tasks = [&mut task0, &mut task1];
    assert_eq!(drive(&mut gp, &cpus, &mut tasks, 0, 0), Ok(()));
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    assert!(gp.barrier_completion());
    assert_eq!(cpus[1].cblist.n_cbs(), 0);
    assert!(cpus.iter().all(|rdp| rdp.barrier_seq_snap == 4));

    gp.rcutree_dead_cpu();
    assert_eq!(gp.state.n_online_cpus, 1);
}

#[test]
fn blocked_reader_pending_retry_resumes_same_barrier() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut gp = Machine::new();
    let cpus = [RcuDataCell::zeroed(), RcuDataCell::zeroed()];
    boot(&mut gp, &cpus);
    task::boot_task_pool(2);
    let mut task0 = task::task_mut(0);
    let mut task1 = task::task_mut(1);
    let mut tasks = [&mut *task0, &mut *task1];
    let mut callback = head();
    CALLS.store(0, Ordering::SeqCst);
    unsafe {
        call_rcu(
            handle(&cpus[0]),
            &mut *callback,
            Some(cb),
            true,
            true,
            &mut gp,
        );
    }
    tasks[0].rcu_read_lock_nesting = 1;
    gp.note_context_switch(tasks[0], handle(&cpus[0]), true);
    assert!(gp.preempt_has_tasks());

    assert_eq!(
        drive(&mut gp, &cpus, &mut tasks, 0, 0),
        Err(rcu::gp::RcuBarrierError::GracePending)
    );
    assert_eq!(CALLS.load(Ordering::SeqCst), 0);
    assert!(!gp.barrier_completion());
    assert_eq!(gp.state.barrier_sequence, 1);

    tasks[0].rcu_read_lock_nesting = 0;
    gp.read_unlock_special(tasks[0], handle(&cpus[0]));
    assert!(!gp.preempt_blocked_readers_cgp());
    assert_eq!(drive(&mut gp, &cpus, &mut tasks, 0, 0), Ok(()));
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(gp.state.barrier_sequence, 4);
    assert!(gp.barrier_completion());
}
