// SPDX-License-Identifier: GPL-2.0-only
use rcu::gp::{boot_smp_cpus_if_needed, gp_state, rcu_data_cpus};
use rcu::RcuData;
use std::sync::{Arc, Barrier};

#[test]
fn concurrent_online_initialization_is_serialized() {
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
