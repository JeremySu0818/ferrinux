// SPDX-License-Identifier: GPL-2.0-only
//! Production-default IDA bitmap-pool initialization regression.

use drivers_base::ida::{bitmap_cache, Ida};
use rcu::gp::{boot_smp_cpus_if_needed, gp_state, rcu_data_cpus, rcu_data_this_cpu};
use xarray::{xa_env_reset, xa_gp_step};

#[test]
fn production_pool_supports_bitmap_and_node_boundaries_without_rebuild() {
    task::boot_task_pool(1);
    gp_state().reset_scenario();
    {
        let cpus = rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: fresh serialized scenario with no callbacks.
            unsafe { rdp.reset() };
        }
    }
    // SAFETY: no previous XArray nodes or IDA bitmaps are live in this
    // separate test process.  Deliberately do not rebuild the IDA pool.
    unsafe { xa_env_reset(128) };
    boot_smp_cpus_if_needed(1);

    assert_eq!(bitmap_cache().cap, 128);
    assert_eq!(bitmap_cache().free_count(), 128);
    let mut ida = Ida::new();
    for expected in 0..=1087 {
        assert_eq!(ida.ida_alloc(), expected, "allocation at {expected}");
    }
    assert_eq!(bitmap_cache().n_alloc, 2);

    ida.ida_destroy();
    let mut sequence = 0;
    for _ in 0..64 {
        unsafe { xa_gp_step(&mut sequence) };
        if rcu_data_this_cpu().cblist.n_cbs() == 0 {
            break;
        }
    }
    assert_eq!(rcu_data_this_cpu().cblist.n_cbs(), 0);
}
