// SPDX-License-Identifier: GPL-2.0-only
use rcu::gp::{boot_smp_cpus_if_needed, gp_state, rcu_data_cpus};
use rcu::RcuData;
use std::sync::{mpsc, Arc, Barrier, Mutex};
use std::time::Duration;

static TEST_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn concurrent_online_initialization_is_serialized() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for _ in 0..8 {
        gp_state().reset_scenario();
        {
            let mut cpus = rcu_data_cpus();
            for rdp in cpus.iter_mut() {
                *rdp = RcuData::zeroed();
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
            let mut cpus = rcu_data_cpus();
            for rdp in cpus.iter_mut() {
                *rdp = RcuData::zeroed();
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
    }
}
