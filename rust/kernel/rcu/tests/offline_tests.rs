// SPDX-License-Identifier: GPL-2.0-only
//! Offline RCU dead-transition and callback-migration regressions.

use core::ptr;
use rcu::gp::{Machine, RCU_GP_DOING_FQS};
use rcu::{
    call_rcu, rcu_seq_snap, RcuDataCell, RcuDataRef, RcuGpSeq, RcuHead, DEFAULT_RCU_BLIMIT,
    RCU_GET_STATE_NOT_TRACKED,
};
use std::sync::Mutex;

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn head() -> Box<RcuHead> {
    Box::new(RcuHead {
        next: ptr::null_mut(),
        func: None,
    })
}

fn cb(_head: *mut RcuHead) {}

fn handle(rdp: &RcuDataCell) -> RcuDataRef {
    // SAFETY: each fixture keeps its cells at stable addresses and serializes
    // all handle use for the duration of the test.
    unsafe { rdp.handle() }
}

fn boot(gp: &mut Machine, cpus: &[RcuDataCell]) {
    gp.reset_barrier_state();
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
    gp.state.ncpus = cpus.len() as i32;
    gp.state.n_online_cpus = cpus.len() as i32;
    gp.node.qsmaskinitnext = (1u64 << cpus.len()) - 1;
    gp.node.expmaskinitnext = gp.node.qsmaskinitnext;
}

fn invoke_chain(rdp: RcuDataRef) {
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
fn dead_transition_migrates_callbacks_and_completes_barrier() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut gp = Machine::new();
    let cpus = [RcuDataCell::zeroed(), RcuDataCell::zeroed()];
    boot(&mut gp, &cpus);
    gp.state.gp_seq = 12;
    gp.state.gp_state = RCU_GP_DOING_FQS;
    gp.node.gp_seq = 12;
    gp.node.qsmask = 0b10;

    let mut old = head();
    let mut source = head();
    unsafe {
        call_rcu(handle(&cpus[0]), &mut *old, Some(cb), true, true, &mut gp);
        call_rcu(
            handle(&cpus[1]),
            &mut *source,
            Some(cb),
            true,
            true,
            &mut gp,
        );
    }
    assert!(handle(&cpus[1]).cblist.accelerate(&RcuGpSeq {
        norm: 13,
        exp: RCU_GET_STATE_NOT_TRACKED,
    }));
    let snapshot = rcu_seq_snap(gp.state.barrier_sequence);
    assert_eq!(gp.rcu_barrier_begin(snapshot), Some(1));

    // SAFETY: the per-CPU cells and task links remain stable and exclusively
    // owned for this transition.
    unsafe { gp.rcutree_report_cpu_dead(&cpus, 1, &mut task::Task::new()) };
    assert_eq!(cpus[1].rcu_ofl_gp_seq, 12);
    assert_eq!(cpus[1].rcu_ofl_gp_state, RCU_GP_DOING_FQS);
    assert!(!cpus[1].cpu_started);
    assert_eq!(gp.node.qsmaskinitnext & 0b10, 0);
    assert_eq!(gp.node.qsmask & 0b10, 0);
    assert_eq!(gp.state.n_online_cpus, 2);

    // SAFETY: the per-CPU array and both callback heads remain at stable
    // addresses and exclusively owned through merge and invocation.
    unsafe { gp.rcutree_migrate_callbacks(&cpus, 1, 0) };
    assert!(!cpus[1].cblist.is_enabled());
    assert_eq!(cpus[1].cblist.n_cbs(), 0);
    assert_eq!(gp.barrier_cpu_count(), 3);
    let old_ptr = Box::as_mut_ptr(&mut old);
    let source_ptr = Box::as_mut_ptr(&mut source);
    let barrier_ptr = handle(&cpus[1]).barrier_head_ptr();
    let mut current = cpus[0].cblist.head();
    assert_eq!(current, old_ptr);
    current = unsafe { (*current).next };
    assert_eq!(current, source_ptr);
    current = unsafe { (*current).next };
    assert_eq!(current, barrier_ptr);
    assert!(unsafe { (*current).next }.is_null());

    invoke_chain(handle(&cpus[0]));
    assert_eq!(gp.barrier_cpu_count(), 2);
    gp.rcu_barrier_remove_initial_count();
    assert!(gp.barrier_completion());
    gp.rcutree_dead_cpu();
    assert_eq!(gp.state.n_online_cpus, 1);
    unsafe { gp.rcu_barrier_end(&cpus) };
    assert_eq!(gp.state.barrier_sequence, 4);
    assert!(cpus.iter().all(|rdp| rdp.barrier_seq_snap == 4));
}

#[test]
fn dead_transition_without_qs_preserves_neighbor_state() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let mut gp = Machine::new();
    let cpus = [RcuDataCell::zeroed(), RcuDataCell::zeroed()];
    boot(&mut gp, &cpus);
    gp.state.gp_seq = 20;
    gp.state.gp_state = RCU_GP_DOING_FQS;
    gp.node.gp_seq = 20;
    gp.node.qsmask = 0;
    gp.node.qsmaskinitnext = 0b10;

    // SAFETY: the per-CPU cells and task links remain stable and exclusively
    // owned for this transition.
    unsafe { gp.rcutree_report_cpu_dead(&cpus, 1, &mut task::Task::new()) };
    assert_eq!(cpus[1].rcu_ofl_gp_seq, 20);
    assert_eq!(cpus[1].rcu_ofl_gp_state, RCU_GP_DOING_FQS);
    assert!(!cpus[1].cpu_started);
    assert_eq!(gp.node.qsmaskinitnext, 0);
    assert_eq!(gp.node.qsmask, 0);
    assert_eq!(gp.state.n_online_cpus, 2);
    gp.rcutree_dead_cpu();
    assert_eq!(gp.state.n_online_cpus, 1);
}
