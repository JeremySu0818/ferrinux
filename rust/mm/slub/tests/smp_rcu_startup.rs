// SPDX-License-Identifier: GPL-2.0-only
mod rcu_fixture;
use buddy::{MIGRATE_UNMOVABLE, ZONE_DMA};
use rcu_fixture::{test_cache, Storage};
use slub::cache::SLAB_TYPESAFE_BY_RCU;
use slub::rcu::{free_slab_deferred, synchronize_rcu};
use slub::sheaf::{new_slab, SlubState};
use slub::slab::{SlabError, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};
use slub::slabmem;

#[test]
fn defer_until_the_callers_rcu_cpu_is_online() {
    task::boot_task_pool(1);
    let mut storage = Storage::default();
    let mut model = storage.seeded_model(1024);
    model
        .oracle_seed_buddy_block(ZONE_DMA, 0, MIGRATE_UNMOVABLE as usize, 800)
        .unwrap();
    let mut state = SlubState::new();
    let zones = [ZONE_DMA];
    let id = state
        .registry
        .insert(test_cache(SLAB_TYPESAFE_BY_RCU))
        .unwrap();
    let slab = new_slab(
        &mut state,
        &mut model,
        &zones,
        id,
        0,
        SLAB_ALLOC_DEFAULT,
        NUMA_NO_NODE,
    )
    .unwrap()
    .unwrap();
    state.migrate_to(1).unwrap();
    assert_eq!(
        synchronize_rcu(&mut state, &mut model, &zones),
        Err(SlabError::RcuCpuUnavailable(1))
    );
    assert_eq!(rcu::gp::gp_state().state.ncpus, 0);
    state.migrate_to(0).unwrap();
    assert_eq!(synchronize_rcu(&mut state, &mut model, &zones), Ok(0));
    state.migrate_to(1).unwrap();
    free_slab_deferred(&mut state, &mut model, id, slab.base_pfn).unwrap();
    assert_eq!(
        synchronize_rcu(&mut state, &mut model, &zones),
        Err(SlabError::RcuCpuUnavailable(1))
    );
    assert_eq!(rcu::gp::gp_state().node.qsmaskinitnext, 1);
    rcu::gp::boot_smp_cpus_if_needed(0b11);
    {
        let _busy = rcu::gp::rcu_data_cpus();
        assert_eq!(
            synchronize_rcu(&mut state, &mut model, &zones),
            Err(SlabError::RcuGracePending)
        );
        assert_eq!(rcu::gp::gp_state().node.qsmaskinitnext, 3);
    }
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().completed_gp, 0);
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 1);
    assert!(slabmem::is_slab(&model, slab.base_pfn));
    assert_eq!(synchronize_rcu(&mut state, &mut model, &zones), Ok(1));
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().pending_len(), 0);
    assert_eq!(state.rcu_for_cpu_ref(1).unwrap().completed_gp, 1);
    assert!(!slabmem::is_slab(&model, slab.base_pfn));
    assert_eq!(state.vmstat.unreclaimable_b, 0);
}
