// SPDX-License-Identifier: GPL-2.0-only
use rcu::gp::{
    boot_smp_cpus_if_needed, gp_state, rcu_data_cpus, RCU_GP_CLEANED, RCU_GP_DOING_FQS, RCU_GP_INIT,
};
use rcu::{RcuDataCell, RcuDataRef};
use std::sync::{mpsc, Arc, Barrier, Mutex};
use std::time::Duration;

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn handle(rdp: &RcuDataCell) -> RcuDataRef {
    // SAFETY: the shared bank guard keeps the cell stable and serialized for
    // this initialization.
    unsafe { rdp.handle() }
}

#[test]
fn concurrent_online_initialization_is_serialized() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for _ in 0..8 {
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
        let barrier = Arc::new(Barrier::new(4));
        let mut threads = Vec::new();
        for cpu in 0..4 {
            let barrier = barrier.clone();
            threads.push(std::thread::spawn(move || {
                barrier.wait();
                boot_smp_cpus_if_needed(1u64 << cpu);
            }));
        }
        for thread in threads {
            thread.join().unwrap();
        }
        let gp = gp_state();
        assert_eq!(gp.state.ncpus, 4);
        assert_eq!(gp.state.n_online_cpus, 4);
        assert_eq!(gp.node.qsmaskinitnext, 0b1111);
        assert_eq!(gp.node.expmaskinitnext, 0b1111);
        let cpus = rcu_data_cpus();
        assert!(cpus.iter().all(|rdp| rdp.beenonline));
    }
}

#[test]
fn boot_initialization_waits_for_runtime_guards() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for hold_gp in [true, false] {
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
        let (held_tx, held_rx) = mpsc::channel();
        let holder = if hold_gp {
            std::thread::spawn(move || {
                let _guard = gp_state();
                held_tx.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(100));
            })
        } else {
            std::thread::spawn(move || {
                let _guard = rcu_data_cpus();
                held_tx.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(100));
            })
        };
        held_rx.recv().unwrap();
        let boot = std::thread::spawn(|| boot_smp_cpus_if_needed(0b0001));
        let boot_result = boot.join();
        holder.join().unwrap();
        boot_result.unwrap();
        let gp = gp_state();
        assert_eq!(gp.state.ncpus, 1);
        assert_eq!(gp.state.n_online_cpus, 1);
        assert_eq!(gp.node.qsmaskinitnext, 0b0001);
        assert_eq!(gp.node.expmaskinitnext, 0b0001);
    }
}

#[test]
fn boot_retry_does_not_recount_expmasked_cpu() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    gp_state().reset_scenario();
    {
        let mut gp = gp_state();
        gp.node.qsmaskinitnext = 0;
        gp.node.expmaskinitnext = 1 << 1;
        gp.state.ncpus = 2;
        gp.state.n_online_cpus = 1;
    }
    {
        let cpus = rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: scenario reset abandons every previous callback and reader.
            unsafe {
                rdp.reset();
            }
        }
        // The pinned offline transition clears cpu_started and qsmaskinitnext
        // but leaves beenonline set.  The callback list may be disabled until
        // prepare_cpu re-enables it during this starting retry.
        let mut rdp = handle(&cpus[1]);
        rdp.beenonline = true;
        rdp.cpu_started = false;
        rdp.mynode_is_root = true;
        rdp.grpmask = 1 << 1;
    }

    boot_smp_cpus_if_needed(1 << 1);
    // A second starting call must take the cpu_started early-out without
    // changing either count or either history mask.
    boot_smp_cpus_if_needed(1 << 1);

    let gp = gp_state();
    assert_eq!(gp.state.ncpus, 2);
    assert_eq!(gp.state.n_online_cpus, 2);
    assert_eq!(gp.node.qsmaskinitnext, 1 << 1);
    assert_eq!(gp.node.expmaskinitnext, 1 << 1);
    let cpus = rcu_data_cpus();
    assert!(cpus[1].cpu_started);
    assert!(cpus[1].beenonline);
    assert!(cpus[1].cblist.is_enabled());
}

#[test]
fn starting_records_online_gp_snapshot_and_retry_preserves_it() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
    {
        let mut gp = gp_state();
        gp.state.gp_seq = 12;
        gp.state.gp_state = RCU_GP_DOING_FQS;
    }

    boot_smp_cpus_if_needed(0b0001);
    {
        let cpus = rcu_data_cpus();
        assert_eq!(cpus[0].rcu_onl_gp_seq, 12);
        assert_eq!(cpus[0].rcu_onl_gp_state, RCU_GP_DOING_FQS);
        assert_eq!(cpus[0].rcu_ofl_gp_seq, 12);
        assert_eq!(cpus[0].rcu_ofl_gp_state, RCU_GP_CLEANED);
        // CPU 1 is possible but not started: it retains the boot snapshot.
        assert_eq!(cpus[1].rcu_onl_gp_seq, 12);
        assert_eq!(cpus[1].rcu_onl_gp_state, RCU_GP_CLEANED);
        assert_eq!(cpus[1].rcu_ofl_gp_seq, 12);
        assert_eq!(cpus[1].rcu_ofl_gp_state, RCU_GP_CLEANED);
    }

    {
        let mut gp = gp_state();
        gp.state.gp_seq = 20;
        gp.state.gp_state = RCU_GP_INIT;
    }
    // An already-started CPU takes the early-out and keeps its old snapshot.
    boot_smp_cpus_if_needed(0b0001);
    assert_eq!(rcu_data_cpus()[0].rcu_onl_gp_seq, 12);
    assert_eq!(rcu_data_cpus()[0].rcu_onl_gp_state, RCU_GP_DOING_FQS);
    assert_eq!(rcu_data_cpus()[0].rcu_ofl_gp_seq, 12);
    assert_eq!(rcu_data_cpus()[0].rcu_ofl_gp_state, RCU_GP_CLEANED);

    // A later starting transition captures the new global sequence and state.
    boot_smp_cpus_if_needed(0b0010);
    let cpus = rcu_data_cpus();
    assert_eq!(cpus[1].rcu_onl_gp_seq, 20);
    assert_eq!(cpus[1].rcu_onl_gp_state, RCU_GP_INIT);
    assert_eq!(cpus[1].rcu_ofl_gp_seq, 12);
    assert_eq!(cpus[1].rcu_ofl_gp_state, RCU_GP_CLEANED);
    assert_eq!(cpus[0].rcu_onl_gp_seq, 12);
    assert_eq!(cpus[0].rcu_onl_gp_state, RCU_GP_DOING_FQS);
    assert_eq!(cpus[0].rcu_ofl_gp_seq, 12);
    assert_eq!(cpus[0].rcu_ofl_gp_state, RCU_GP_CLEANED);
}
