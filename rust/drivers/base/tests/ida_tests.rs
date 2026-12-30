// SPDX-License-Identifier: GPL-2.0-only
//! XArray-backed IDA representation and failure-path regressions.

use drivers_base::ida::{bitmap_cache, Ida, IDA_BITMAP_BITS, IDA_INIT_FLAGS};
use rcu::gp::{boot_smp_cpus_if_needed, gp_state, rcu_data_cpus, rcu_data_this_cpu};
use std::sync::{Mutex, MutexGuard};
use xarray::{
    node_cache, xa_env_reset, xa_gp_step, xa_is_node, xa_is_value, xa_to_value, GFP_KERNEL,
};

static LOCK: Mutex<()> = Mutex::new(());

fn begin(cap: usize) -> MutexGuard<'static, ()> {
    let guard = LOCK.lock().unwrap_or_else(|error| error.into_inner());
    task::boot_task_pool(1);
    {
        let mut gp = gp_state();
        gp.reset_scenario();
    }
    {
        let cpus = rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: this is a fresh, serialized scenario with no callbacks.
            unsafe { rdp.reset() };
        }
    }
    // SAFETY: all previous nodes and callbacks have been abandoned.
    unsafe { xa_env_reset(cap) };
    boot_smp_cpus_if_needed(1);
    // SAFETY: no IDA bitmap is live in this fresh scenario.
    unsafe { bitmap_cache().rebuild(cap) };
    guard
}

fn allocate_range(ida: &mut Ida, first: i32, last: i32) {
    for expected in first..=last {
        assert_eq!(ida.ida_alloc(), expected, "allocation at {expected}");
    }
}

fn allocate_through(ida: &mut Ida, last: i32) {
    allocate_range(ida, 0, last);
}

fn drain_callbacks() {
    let mut sequence = 0;
    for _ in 0..256 {
        unsafe { xa_gp_step(&mut sequence) };
        if rcu_data_this_cpu().cblist.n_cbs() == 0 {
            break;
        }
    }
    assert_eq!(rcu_data_this_cpu().cblist.n_cbs(), 0);
}

#[test]
fn value_bitmap_and_xarray_node_boundaries() {
    let _guard = begin(128);
    let mut ida = Ida::new();
    assert_eq!(ida.flags(), IDA_INIT_FLAGS);

    allocate_through(&mut ida, 62);
    let head = ida.head();
    assert!(xa_is_value(head));
    let value = xa_to_value(head);
    assert_ne!(value & (1u64 << 62), 0);
    assert_eq!(bitmap_cache().n_alloc, 0);

    assert_eq!(ida.ida_alloc(), 63);
    let head = ida.head();
    assert!(!xa_is_value(head));
    assert!(!xa_is_node(head));
    assert_eq!(head & 3, 0);
    assert_eq!(bitmap_cache().n_alloc, 1);
    assert!(ida.is_allocated(63));

    allocate_range(&mut ida, 64, 1023);
    let nodes_before = node_cache().n_alloc;
    assert_eq!(ida.ida_alloc(), 1024);
    assert!(node_cache().n_alloc > nodes_before);
    assert!(ida.is_allocated(1024));
    assert_eq!(bitmap_cache().n_alloc, 1);

    for id in [0, 62, 63, 1024] {
        ida.ida_free(id);
        assert!(!ida.is_allocated(id));
    }
    for expected in [0, 62, 63, 1024] {
        assert_eq!(ida.ida_alloc(), expected);
    }

    ida.ida_destroy();
    assert!(ida.is_empty());
    assert_eq!(bitmap_cache().free_count(), 128);
    for id in [0, 1, 62, 63, 64, 1023, 1024] {
        assert!(!ida.is_allocated(id));
    }
}

#[test]
fn full_value_range_rejection_preserves_the_value_entry() {
    let _guard = begin(16);
    let mut ida = Ida::new();
    allocate_through(&mut ida, 62);
    let head_before = ida.head();
    let allocations_before = bitmap_cache().n_alloc;

    // The pinned find_next_zero_bit candidate is 63, above this range's max.
    // It must return -ENOSPC before converting the full value to a bitmap.
    let result = ida.ida_alloc_range(0, 62, GFP_KERNEL);
    let head_after = ida.head();
    let allocations_after = bitmap_cache().n_alloc;
    ida.ida_destroy();

    assert_eq!(result, -28);
    assert_eq!(head_after, head_before);
    assert!(xa_is_value(head_after));
    assert_eq!(allocations_after, allocations_before);
}

#[test]
fn lowest_free_reuse_and_invalid_free_warning() {
    let _guard = begin(16);
    let mut ida = Ida::new();
    allocate_through(&mut ida, 2);
    ida.ida_free(1);
    assert_eq!(ida.ida_alloc(), 1);
    assert!(ida.is_allocated(1));

    ida.ida_free(99);
    assert_eq!(ida.warning_count(), 1);
    ida.ida_free(-1);
    assert_eq!(ida.warning_count(), 1);
    assert!(ida.is_allocated(0));
    assert!(ida.is_allocated(1));
    assert!(ida.is_allocated(2));

    ida.ida_destroy();
    assert!(ida.is_empty());
    assert_eq!(ida.ida_alloc(), 0);
}

#[test]
fn large_allocate_free_reuse_and_destroy_cycle() {
    let _guard = begin(128);
    let mut ida = Ida::new();
    for expected in 0..10000 {
        assert_eq!(ida.ida_alloc(), expected);
    }
    ida.ida_free(20);
    ida.ida_free(21);
    assert_eq!(ida.ida_alloc(), 20);
    assert_eq!(ida.ida_alloc(), 21);
    assert_eq!(ida.ida_alloc(), 10000);
    for id in 0..5000 {
        ida.ida_free(id);
    }
    assert_eq!(ida.ida_alloc_min(5000), 10001);
    ida.ida_destroy();
    assert!(ida.is_empty());
    drain_callbacks();
}

#[test]
fn conversion_and_destroy_at_tree_bases() {
    let _guard = begin(128);
    let mut ida = Ida::new();
    for base in [0, 1024, 65536] {
        assert_eq!(ida.ida_alloc_min(base + 1), (base + 1) as i32);
        assert_eq!(ida.ida_alloc_min(base + 64), (base + 64) as i32);
        ida.ida_free((base + 1) as i32);
        ida.ida_free((base + 64) as i32);
        assert!(ida.is_empty(), "base {base}");
        drain_callbacks();
    }
    for base in [0, 1, 1023, 1024, 12345678] {
        assert_eq!(ida.ida_alloc_min(base), base as i32);
        assert!(!ida.is_empty());
        ida.ida_destroy();
        assert!(ida.is_empty(), "base {base}");
        drain_callbacks();
    }
}

#[test]
fn maximum_id_boundary_returns_enospc_without_overflow() {
    let _guard = begin(128);
    let mut ida = Ida::new();
    for count in [1u32, 2, 64, 1024] {
        let base = (i32::MAX as u32) + 1 - count;
        for offset in 0..count {
            assert_eq!(ida.ida_alloc_min(base + offset), (base + offset) as i32);
        }
        assert_eq!(ida.ida_alloc_min(base), -28);
        ida.ida_destroy();
        assert!(ida.is_empty());
        drain_callbacks();
    }
}

#[test]
fn find_first_range_covers_value_bitmap_and_tree_entries() {
    let _guard = begin(128);
    let mut ida = Ida::new();
    assert_eq!(ida.ida_find_first(), -2);
    assert!(!ida.ida_exists(0));

    assert_eq!(ida.ida_alloc_min(3), 3);
    assert!(ida.ida_exists(3));
    assert!(!ida.ida_exists(0));
    assert_eq!(ida.ida_alloc_min(63), 63);
    assert_eq!(ida.ida_alloc_min(1023), 1023);
    let high = ((1 << 20) - 1) as u32;
    assert_eq!(ida.ida_alloc_min(high), high as i32);

    assert_eq!(ida.ida_find_first(), 3);
    assert_eq!(ida.ida_find_first_range(u32::MAX, 2), -22);
    assert_eq!(ida.ida_find_first_range(0, 2), -2);
    assert_eq!(ida.ida_find_first_range(0, 3), 3);
    assert_eq!(ida.ida_find_first_range(1, 3), 3);
    assert_eq!(ida.ida_find_first_range(3, 3), 3);
    assert_eq!(ida.ida_find_first_range(2, 4), 3);
    assert_eq!(ida.ida_find_first_range(4, 3), -2);
    assert_eq!(ida.ida_find_first_range(4, 60), -2);
    assert_eq!(ida.ida_find_first_range(4, 64), 63);
    assert_eq!(ida.ida_find_first_range(63, 63), 63);
    assert_eq!(ida.ida_find_first_range(64, 1026), 1023);
    assert_eq!(ida.ida_find_first_range(1023, 1023), 1023);
    assert_eq!(ida.ida_find_first_range(1023, high), 1023);
    assert_eq!(ida.ida_find_first_range(1024, high), high as i32);
    assert_eq!(ida.ida_find_first_range(1 << 20, i32::MAX as u32), -2);

    for id in [3, 63, 1023, high as i32] {
        ida.ida_free(id);
    }
    assert!(ida.is_empty());
    assert_eq!(ida.ida_find_first(), -2);
}

#[test]
fn find_first_range_preserves_the_pinned_first_entry_boundary() {
    let _guard = begin(128);
    let mut ida = Ida::new();
    for id in [
        13, 19, 20, 34, 187, 373, 519, 521, 670, 679, 736, 745, 754, 943, 957, 989, 1054, 1082,
        1165, 1569, 1650,
    ] {
        assert_eq!(ida.ida_alloc_min(id as u32), id);
    }

    // The pinned xa_find starts at index zero and stops at the first
    // nonempty entry.  Its suffix has no set bit at or after 1001, so the
    // lookup returns -ENOENT instead of continuing to the entry at 1024.
    assert_eq!(ida.ida_find_first_range(1001, 2023), -2);
    assert_eq!(ida.ida_find_first_range(1024, 2023), 1054);
    ida.ida_destroy();
    drain_callbacks();
}

#[test]
fn bitmap_and_node_allocation_failures_preserve_the_old_entry() {
    let _guard = begin(16);
    let mut ida = Ida::new();
    allocate_through(&mut ida, 62);

    // Fail both the NOWAIT attempt and the caller-GFP reservation.
    bitmap_cache().fail_next = 2;
    assert_eq!(ida.ida_alloc(), -12);
    assert!(ida.is_allocated(62));
    assert!(!ida.is_allocated(63));
    assert_eq!(bitmap_cache().n_fail, 2);
    bitmap_cache().fail_next = 0;
    assert_eq!(ida.ida_alloc(), 63);

    allocate_range(&mut ida, 64, 1023);
    node_cache().fail_next = 2;
    assert_eq!(ida.ida_alloc(), -12);
    assert!(ida.is_allocated(1023));
    assert!(!ida.is_allocated(1024));
    assert_eq!(ida.entry(1), 0);
    node_cache().fail_next = 0;
    assert_eq!(ida.ida_alloc(), 1024);
    assert!(ida.is_allocated(1024));
}

#[test]
fn destroy_releases_bitmaps_and_leaves_only_real_rcu_callbacks() {
    let _guard = begin(128);
    let mut ida = Ida::new();
    allocate_through(&mut ida, IDA_BITMAP_BITS as i32);
    assert_eq!(bitmap_cache().n_alloc, 1);

    ida.ida_destroy();
    assert!(ida.is_empty());
    assert_eq!(bitmap_cache().free_count(), 128);
    let cache = node_cache();
    let pending = rcu_data_this_cpu().cblist.n_cbs() as usize;
    assert!(pending >= 1, "node destruction must enqueue real callbacks");
    assert_eq!(cache.n_alloc as usize - cache.n_free as usize, pending);
    drop(cache);

    let mut sequence = 0;
    for _ in 0..64 {
        unsafe { xa_gp_step(&mut sequence) };
        if rcu_data_this_cpu().cblist.n_cbs() == 0 {
            break;
        }
    }
    assert_eq!(rcu_data_this_cpu().cblist.n_cbs(), 0);
    let cache = node_cache();
    assert_eq!(cache.n_alloc, cache.n_free);
}

#[test]
fn sparse_bitmap_retry_releases_unpublished_reservation() {
    let _guard = begin(8);
    let mut ida = Ida::new();
    bitmap_cache().fail_next = 1;
    node_cache().fail_next = 2;
    assert_eq!(ida.ida_alloc_range(1087, 1087, GFP_KERNEL), -12);
    assert_eq!(bitmap_cache().n_alloc, 1);
    assert_eq!(bitmap_cache().n_free, 1);
    assert_eq!(bitmap_cache().free_count(), 8);
    assert_eq!(ida.entry(1), 0);
    node_cache().fail_next = 0;
    bitmap_cache().fail_next = 1;
    assert_eq!(ida.ida_alloc_range(1087, 1087, GFP_KERNEL), 1087);
    assert!(ida.is_allocated(1087));
    assert!(!ida.is_allocated(1086));
    ida.ida_destroy();
    drain_callbacks();
    assert_eq!(bitmap_cache().free_count(), 8);
}
