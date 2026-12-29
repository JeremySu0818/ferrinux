// SPDX-License-Identifier: GPL-2.0-only
//! Focused `rcu_barrier_entrain` and callback-completion regressions.

use core::ptr;
use rcu::gp::Machine;
use rcu::{call_rcu, rcu_seq_snap, RcuData, RcuHead, DEFAULT_RCU_BLIMIT};
use std::cell::RefCell;
use std::sync::Mutex;

static TEST_LOCK: Mutex<()> = Mutex::new(());
thread_local! {
    static TRACE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn cb_a(_head: *mut RcuHead) {
    TRACE.with(|trace| trace.borrow_mut().push(1));
}

fn cb_b(_head: *mut RcuHead) {
    TRACE.with(|trace| trace.borrow_mut().push(2));
}

fn head() -> Box<RcuHead> {
    Box::new(RcuHead {
        next: ptr::null_mut(),
        func: None,
    })
}

fn init_cpus(cpus: &mut [RcuData]) {
    for rdp in cpus {
        rdp.cblist.init();
        rdp.blimit = DEFAULT_RCU_BLIMIT;
    }
}

/// Invoke the stored callbacks in their linked FIFO order.  Save `next`
/// before invocation because the barrier callback marks its own head by
/// setting `next = head`.
fn invoke_chain(rdp: &mut RcuData) {
    let mut current = rdp.cblist.head();
    while !current.is_null() {
        let next = unsafe { (*current).next };
        let callback = unsafe { (*current).func.take() };
        if let Some(callback) = callback {
            unsafe { callback(current) };
        }
        current = next;
    }
}

#[test]
fn empty_entrain_marks_snapshot_and_initial_count_completes() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut gp = Machine::new();
    gp.reset_barrier_state();
    let mut cpus = [RcuData::zeroed(), RcuData::zeroed()];
    init_cpus(&mut cpus);

    // Before an operation starts, the sequence guard rejects entrainment.
    assert!(!gp.rcu_barrier_entrain(&mut cpus[0]));
    assert_eq!(cpus[0].barrier_seq_snap, 0);
    assert!(cpus[0].barrier_head.func.is_none());

    let snapshot = rcu_seq_snap(gp.state.barrier_sequence);
    assert_eq!(gp.rcu_barrier_begin(snapshot), Some(1));
    assert_eq!(gp.barrier_cpu_count(), 2);
    assert!(!gp.barrier_completion());
    // An empty list does not acquire a callback reference, but the pinned
    // helper still publishes the sequence snapshot and installs the head func.
    assert!(!gp.rcu_barrier_entrain(&mut cpus[0]));
    assert_eq!(cpus[0].barrier_seq_snap, 1);
    assert_eq!(cpus[0].cblist.n_cbs(), 0);
    assert_eq!(gp.barrier_cpu_count(), 2);
    assert!(cpus[0].barrier_head.func.is_some());

    gp.rcu_barrier_remove_initial_count();
    assert_eq!(gp.barrier_cpu_count(), 0);
    assert!(gp.barrier_completion());
    gp.rcu_barrier_end(&mut cpus);
    assert_eq!(gp.state.barrier_sequence, 4);
    assert!(cpus.iter().all(|rdp| rdp.barrier_seq_snap == 4));
}

#[test]
fn callback_fifo_count_completion_and_next_barrier() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    TRACE.with(|trace| trace.borrow_mut().clear());
    let mut gp = Machine::new();
    gp.reset_barrier_state();
    let mut cpus = [RcuData::zeroed(), RcuData::zeroed()];
    init_cpus(&mut cpus);
    let mut first = head();
    let mut second = head();

    let snapshot = rcu_seq_snap(gp.state.barrier_sequence);
    let gseq = gp.rcu_barrier_begin(snapshot).unwrap();
    unsafe {
        call_rcu(&mut cpus[0], &mut *first, Some(cb_a), true, true, &mut gp);
        call_rcu(&mut cpus[0], &mut *second, Some(cb_b), true, true, &mut gp);
    }
    assert_eq!(cpus[0].cblist.n_cbs(), 2);
    assert!(gp.rcu_barrier_entrain(&mut cpus[0]));
    assert_eq!(cpus[0].cblist.n_cbs(), 3);
    assert_eq!(cpus[0].barrier_seq_snap, gseq);
    assert_eq!(gp.barrier_cpu_count(), 3);
    // A repeated entrain for the same sequence is suppressed by the snapshot
    // state guard and cannot add a duplicate callback/reference.
    assert!(!gp.rcu_barrier_entrain(&mut cpus[0]));
    assert_eq!(cpus[0].cblist.n_cbs(), 3);
    assert_eq!(gp.barrier_cpu_count(), 3);

    let barrier = &raw mut cpus[0].barrier_head;
    invoke_chain(&mut cpus[0]);
    TRACE.with(|trace| assert_eq!(&*trace.borrow(), &[1, 2]));
    assert_eq!(unsafe { (*barrier).next }, barrier);
    assert_eq!(gp.barrier_cpu_count(), 2);
    assert!(!gp.barrier_completion());
    gp.rcu_barrier_remove_initial_count();
    assert_eq!(gp.barrier_cpu_count(), 0);
    assert!(gp.barrier_completion());
    gp.rcu_barrier_end(&mut cpus);
    assert_eq!(gp.state.barrier_sequence, 4);
    assert!(cpus.iter().all(|rdp| rdp.barrier_seq_snap == 4));

    // CPU1 was empty and received the end snapshot.  A new operation therefore
    // passes the same guard and entrains exactly one new head on that CPU.
    let mut third = head();
    let next_snapshot = rcu_seq_snap(gp.state.barrier_sequence);
    let next_gseq = gp.rcu_barrier_begin(next_snapshot).unwrap();
    assert_eq!(next_gseq, 5);
    unsafe {
        call_rcu(&mut cpus[1], &mut *third, Some(cb_a), true, true, &mut gp);
    }
    assert!(gp.rcu_barrier_entrain(&mut cpus[1]));
    assert_eq!(cpus[1].barrier_seq_snap, next_gseq);
    assert_eq!(gp.barrier_cpu_count(), 3);
    invoke_chain(&mut cpus[1]);
    gp.rcu_barrier_remove_initial_count();
    assert!(gp.barrier_completion());
    gp.rcu_barrier_end(&mut cpus);
    assert_eq!(gp.state.barrier_sequence, 8);
    assert!(cpus.iter().all(|rdp| rdp.barrier_seq_snap == 8));
}

#[test]
fn early_exit_preserves_barrier_state() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut gp = Machine::new();
    gp.reset_barrier_state();
    let snapshot = rcu_seq_snap(gp.state.barrier_sequence);
    assert!(gp.rcu_barrier_begin(snapshot).is_some());
    gp.rcu_barrier_end(&mut []);
    // A caller holding the old snapshot observes that the operation already
    // completed and must not restart the count or completion state.
    assert!(gp.rcu_barrier_begin(snapshot).is_none());
    assert_eq!(gp.barrier_cpu_count(), 2);
    assert!(!gp.barrier_completion());
}
