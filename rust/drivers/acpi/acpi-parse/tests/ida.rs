// SPDX-License-Identifier: GPL-2.0-only
//! Per-HID IDA lifecycle and bus-id formatting regressions.

use acpi_parse::devices::{write_bid, DeviceSet, HidCounters, BUS_ID_BYTES, DEV_NAME_BYTES};
use idr::bitmap_cache;
use rcu::gp::{boot_smp_cpus_if_needed, gp_state, rcu_data_cpus};
use std::sync::{Mutex, MutexGuard};
use xarray::xa_env_reset;

static LOCK: Mutex<()> = Mutex::new(());

fn begin(cap: usize) -> MutexGuard<'static, ()> {
    let guard = LOCK.lock().unwrap_or_else(|error| error.into_inner());
    task::boot_task_pool(1);
    gp_state().reset_scenario();
    {
        let cpus = rcu_data_cpus();
        for rdp in cpus.iter() {
            // SAFETY: fresh serialized scenario with no callbacks.
            unsafe { rdp.reset() };
        }
    }
    // SAFETY: all previous XArray nodes and callbacks have been abandoned.
    unsafe { xa_env_reset(cap) };
    boot_smp_cpus_if_needed(1);
    // SAFETY: no IDA bitmap is live in this fresh scenario.
    unsafe { bitmap_cache().rebuild(cap) };
    guard
}

#[test]
fn bus_id_uses_minimum_width_not_byte_truncation() {
    for (instance, expected) in [
        (0, &b"PNP0C0F:00"[..]),
        (1, &b"PNP0C0F:01"[..]),
        (0xabc, &b"PNP0C0F:abc"[..]),
        (0x1234, &b"PNP0C0F:1234"[..]),
        (u32::MAX, &b"PNP0C0F:ffffffff"[..]),
    ] {
        let mut bid = [0u8; DEV_NAME_BYTES];
        let len = write_bid(&mut bid, b"PNP0C0F", instance).unwrap();
        assert_eq!(&bid[..len], expected, "instance {instance:#x}");
    }
}

#[test]
fn bus_id_storage_does_not_inherit_dev_name_capacity() {
    let set = DeviceSet::new();
    assert_eq!(BUS_ID_BYTES, 8);
    assert_eq!(set.devs[0].bus_id.len(), BUS_ID_BYTES);
    assert_eq!(set.devs[0].dev_name.len(), DEV_NAME_BYTES);
}

#[test]
fn per_hid_free_reuses_lowest_free_and_reports_empty() {
    let _guard = begin(32);
    let mut counters = HidCounters::new();
    assert_eq!(counters.alloc(b"TEST").unwrap(), 0);
    assert_eq!(counters.alloc(b"TEST").unwrap(), 1);
    assert!(counters.free(b"TEST", 0));
    assert_eq!(counters.alloc(b"TEST").unwrap(), 0);
    assert!(counters.free(b"TEST", 1));
    assert!(counters.free(b"TEST", 0));
    assert!(counters.is_empty(b"TEST"));
    assert!(!counters.free(b"OTHER", 0));
}

#[test]
fn per_hid_bitmap_retries_first_miss_without_losing_instances() {
    let _guard = begin(1);
    let mut counters = HidCounters::new();
    for id in 0..63 {
        assert_eq!(counters.alloc(b"A").unwrap(), id);
    }
    bitmap_cache().fail_next = 1;
    assert_eq!(counters.alloc(b"A").unwrap(), 63);
    assert_eq!(bitmap_cache().n_fail, 1);
    assert_eq!(bitmap_cache().free_count(), 0);
    for id in 0..64 {
        assert!(counters.free(b"A", id));
    }
    assert_eq!(bitmap_cache().free_count(), 1);
}

#[test]
fn last_instance_releases_only_its_own_hid_slot() {
    let _guard = begin(8);
    let mut counters = HidCounters::new();
    assert_eq!(counters.alloc(b"").unwrap(), 0);
    for id in 0..=1024 {
        assert_eq!(counters.alloc(b"live").unwrap(), id);
    }
    assert!(counters.free(b"", 0));
    assert!(!counters.free(b"", 0));
    for n in 0..=acpi_parse::devices::MAX_DEVICES {
        let key = format!("slot{n}");
        assert_eq!(counters.alloc(key.as_bytes()).unwrap(), 0);
        assert!(counters.free(key.as_bytes(), 0));
    }
    assert_eq!(counters.alloc(b"live").unwrap(), 1025);
    for id in 0..=1025 {
        assert!(counters.free(b"live", id));
    }
    assert!(!counters.free(b"live", 0));
    assert!(rcu::gp::rcu_data_this_cpu().cblist.n_cbs() > 0);
    assert_eq!(counters.alloc(b"first").unwrap(), 0);
    assert_eq!(counters.alloc(b"next").unwrap(), 0);
    let mut sequence = 0;
    for _ in 0..256 {
        // SAFETY: serialized boot CPU owns the test callback queue.
        unsafe { xarray::xa_gp_step(&mut sequence) };
        if rcu::gp::rcu_data_this_cpu().cblist.n_cbs() == 0 {
            break;
        }
    }
    assert_eq!(rcu::gp::rcu_data_this_cpu().cblist.n_cbs(), 0);
    assert_eq!(counters.alloc(b"next").unwrap(), 1);
    assert_eq!(counters.alloc(b"live").unwrap(), 0);
    assert_eq!(bitmap_cache().free_count(), 8);
}
