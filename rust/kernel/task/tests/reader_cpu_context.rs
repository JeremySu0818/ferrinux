// SPDX-License-Identifier: GPL-2.0-only
use rcu::gp::{boot_smp_cpus_if_needed, gp_state, rcu_data_cpus, DEFER_QS_IDLE, DEFER_QS_PENDING};
use rcu::{RcuDataCell, RcuDataRef};

fn handle(rdp: &RcuDataCell) -> RcuDataRef {
    // SAFETY: the shared bank guard keeps the cell stable and serialized for
    // the complete operation.
    unsafe { rdp.handle() }
}

fn reset() {
    task::boot_task_pool(1);
    gp_state().reset_scenario();
    let cpus = rcu_data_cpus();
    for rdp in cpus.iter() {
        // SAFETY: scenario reset abandons every previous callback and reader.
        unsafe {
            rdp.reset();
        }
    }
}

fn arm_reader() {
    boot_smp_cpus_if_needed(0b1111);
    {
        let cpus = rcu_data_cpus();
        let mut rdp0 = handle(&cpus[0]);
        let mut rdp1 = handle(&cpus[1]);
        rdp0.defer_qs_pending = DEFER_QS_PENDING;
        rdp1.defer_qs_pending = DEFER_QS_PENDING;
    }
    let mut task = task::current();
    task.rcu_read_lock_nesting = 1;
    task.special_set(0x0100);
}

#[test]
fn reader_uses_the_callers_cpu_slot() {
    // Same-CPU control: the existing BSP projection clears slot 0.
    reset();
    arm_reader();
    task::rcu_read_unlock();
    {
        let cpus = rcu_data_cpus();
        assert_eq!(cpus[0].defer_qs_pending, DEFER_QS_IDLE);
        assert_eq!(cpus[1].defer_qs_pending, DEFER_QS_PENDING);
    }

    // Intended caller CPU 1: only slot 1 may be drained.  The baseline
    // incorrectly drains slot 0 and leaves slot 1 pending.
    reset();
    arm_reader();
    task::rcu_read_unlock_on_cpu(1);
    {
        let cpus = rcu_data_cpus();
        std::println!(
            "reader slots pending0={} pending1={}",
            cpus[0].defer_qs_pending,
            cpus[1].defer_qs_pending
        );
        assert_eq!(cpus[0].defer_qs_pending, DEFER_QS_PENDING);
        assert_eq!(cpus[1].defer_qs_pending, DEFER_QS_IDLE);
    }

    // The static bank initializer establishes each possible CPU independently.
    reset();
    boot_smp_cpus_if_needed(0b1111);
    {
        let gp = gp_state();
        assert_eq!(gp.state.ncpus, 4);
        assert_eq!(gp.state.n_online_cpus, 4);
        assert_eq!(gp.node.qsmaskinitnext, 0b1111);
    }

    // A partial online mask leaves offline online-state untouched while
    // preserving possible-CPU geometry, and can be completed later without
    // duplicating the existing online counts.
    reset();
    boot_smp_cpus_if_needed(0b0101);
    {
        let gp = gp_state();
        assert_eq!(gp.state.ncpus, 2);
        assert_eq!(gp.state.n_online_cpus, 2);
        assert_eq!(gp.node.qsmaskinitnext, 0b0101);
    }
    {
        let cpus = rcu_data_cpus();
        for cpu in [0, 2] {
            assert!(cpus[cpu].beenonline);
            assert!(cpus[cpu].mynode_is_root);
            assert_eq!(cpus[cpu].grpmask, 1u64 << cpu);
            assert!(cpus[cpu].cblist.is_enabled());
        }
        for cpu in [1, 3] {
            // rcu_init_one wires geometry for every possible CPU.  These
            // slots have not been prepared or published as online.
            assert!(!cpus[cpu].beenonline);
            assert!(cpus[cpu].mynode_is_root);
            assert_eq!(cpus[cpu].grpmask, 1u64 << cpu);
            assert_eq!(cpus[cpu].blimit, 0);
            assert!(!cpus[cpu].cblist.is_enabled());
            assert_eq!(cpus[cpu].defer_qs_pending, DEFER_QS_IDLE);
        }
    }
    boot_smp_cpus_if_needed(0b1111);
    {
        let gp = gp_state();
        assert_eq!(gp.state.ncpus, 4);
        assert_eq!(gp.state.n_online_cpus, 4);
        assert_eq!(gp.node.qsmaskinitnext, 0b1111);
    }

    // An inconsistent existing online slot is rejected before any new CPU
    // is initialized, so the panic cannot leave a partial mask transition.
    reset();
    boot_smp_cpus_if_needed(0b0101);
    {
        let cpus = rcu_data_cpus();
        let mut rdp = handle(&cpus[2]);
        rdp.grpmask = 0;
    }
    assert!(std::panic::catch_unwind(|| boot_smp_cpus_if_needed(0b0111)).is_err());
    {
        let gp = gp_state();
        assert_eq!(gp.state.ncpus, 2);
        assert_eq!(gp.state.n_online_cpus, 2);
        assert_eq!(gp.node.qsmaskinitnext, 0b0101);
        let cpus = rcu_data_cpus();
        assert!(!cpus[1].beenonline);
        assert_eq!(cpus[1].blimit, 0);
        assert!(!cpus[1].cblist.is_enabled());
        assert_eq!(cpus[2].grpmask, 0);
    }

    // An invalid explicit CPU is rejected before reader nesting or the
    // special word changes.
    reset();
    {
        let mut t = task::current();
        t.rcu_read_lock_nesting = 1;
        t.special_set(0x0100);
    }
    assert!(
        std::panic::catch_unwind(|| { task::rcu_read_unlock_on_cpu(rcu::gp::RCU_MODEL_CPUS) })
            .is_err()
    );
    {
        let t = task::current();
        assert_eq!(t.rcu_read_lock_nesting, 1);
        assert_eq!(t.special_s(), 0x0100);
    }

    // Early BSP initialization followed by each AP's online publication
    // must preserve the existing slots and add exactly one online CPU.
    reset();
    boot_smp_cpus_if_needed(0b0001);
    {
        let gp = gp_state();
        assert_eq!(gp.state.ncpus, 1);
        assert_eq!(gp.state.n_online_cpus, 1);
        assert_eq!(gp.node.qsmaskinitnext, 0b0001);
    }
    boot_smp_cpus_if_needed(0b0011);
    {
        let gp = gp_state();
        assert_eq!(gp.state.ncpus, 2);
        assert_eq!(gp.state.n_online_cpus, 2);
        assert_eq!(gp.node.qsmaskinitnext, 0b0011);
        let cpus = rcu_data_cpus();
        assert!(cpus[0].beenonline);
        assert!(cpus[1].beenonline);
        assert!(!cpus[2].beenonline);
        assert_eq!(cpus[0].grpmask, 1);
        assert_eq!(cpus[1].grpmask, 2);
    }
    boot_smp_cpus_if_needed(0b0111);
    {
        let gp = gp_state();
        assert_eq!(gp.state.ncpus, 3);
        assert_eq!(gp.state.n_online_cpus, 3);
        assert_eq!(gp.node.qsmaskinitnext, 0b0111);
        let cpus = rcu_data_cpus();
        assert!(cpus[2].beenonline);
        assert!(!cpus[3].beenonline);
    }

    // Upgrading a BSP-initialized bank must not duplicate online counts.
    reset();
    {
        let mut gp = gp_state();
        let cpus = rcu_data_cpus();
        gp.boot_bsp(handle(&cpus[0]));
        assert_eq!(gp.state.ncpus, 1);
    }
    boot_smp_cpus_if_needed(0b1111);
    {
        let gp = gp_state();
        assert_eq!(gp.state.ncpus, 4);
        assert_eq!(gp.state.n_online_cpus, 4);
        assert_eq!(gp.node.qsmaskinitnext, 0b1111);
    }
    let cpus = rcu_data_cpus();
    for (cpu, rdp) in cpus.iter().enumerate() {
        assert!(rdp.beenonline);
        assert!(rdp.mynode_is_root);
        assert_eq!(rdp.grpmask, 1u64 << cpu);
        assert_eq!(rdp.blimit, rcu::DEFAULT_RCU_BLIMIT);
        assert!(rdp.cblist.is_enabled());
    }
    std::println!("per-cpu bank initialized for {} CPUs", cpus.len());
}
