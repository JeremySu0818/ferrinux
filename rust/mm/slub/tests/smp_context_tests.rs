// SPDX-License-Identifier: GPL-2.0-only
mod rcu_fixture;
use rcu::{RcuDataCell, RcuDataRef};
use rcu_fixture::*;
use slub::rcu::synchronize_rcu;
use slub::sheaf::SlubState;

fn handle(rdp: &RcuDataCell) -> RcuDataRef {
    // SAFETY: the shared bank guard keeps the cell stable and serialized for
    // the complete operation.
    unsafe { rdp.handle() }
}

fn run(caller: usize) -> (u64, u64) {
    task::boot_task_pool(1);
    {
        let mut gp = rcu::gp::gp_state();
        gp.reset_scenario();
        gp.state.ncpus = 2;
        gp.state.n_online_cpus = 2;
        gp.node.gp_seq_needed = 12;
        gp.node.qsmaskinitnext = 0b0011;
    }
    {
        let cpus = rcu::gp::rcu_data_cpus();
        for (cpu, rdp) in cpus.iter().take(2).enumerate() {
            let mut rdp = handle(rdp);
            rdp.beenonline = true;
            rdp.cpu_started = true;
            rdp.grpmask = 1u64 << cpu;
            rdp.mynode_is_root = true;
            rdp.blimit = rcu::DEFAULT_RCU_BLIMIT;
            rdp.cblist.init();
        }
        let mut rdp0 = handle(&cpus[0]);
        let mut rdp1 = handle(&cpus[1]);
        rdp0.gp_seq_needed = 111;
        rdp1.gp_seq_needed = 222;
    }
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    let mut state = SlubState::new();
    let cache = state.registry.insert(test_cache(0)).unwrap();
    assert_eq!(cache, 0);
    state.migrate_to(caller).unwrap();
    let zones = [buddy::ZONE_DMA];
    let result = synchronize_rcu(&mut state, &mut model, &zones);
    assert!(matches!(
        result,
        Err(slub::slab::SlabError::RcuGracePending)
    ));
    let cpus = rcu::gp::rcu_data_cpus();
    (cpus[0].gp_seq_needed, cpus[1].gp_seq_needed)
}

#[test]
fn caller_start_updates_the_caller_slot_not_the_gp_slot() {
    let control = run(0);
    let actual = run(1);
    std::println!("control={control:?} caller1={actual:?}");
    assert_eq!(control, (12, 222));
    assert_eq!(actual, (111, 12));
}
