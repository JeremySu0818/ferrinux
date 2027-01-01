use task::{posix_timer::PosixTimerStore, CpuClockClass};

#[test]
fn posix_timer_ids_deadlines_and_delete_are_real_state() {
    let mut store = PosixTimerStore::new();
    let first = store.alloc(CpuClockClass::Sched).unwrap();
    let second = store.alloc(CpuClockClass::Virt).unwrap();
    assert_eq!((first, second), (0, 1));
    assert_eq!(store.class(first), Some(CpuClockClass::Sched));
    assert_eq!(
        store.get(first, 100),
        Some(task::posix_timer::PosixTimerSpec {
            interval_ns: 0,
            value_ns: 0,
        })
    );

    let old = store.set(first, 0, 1_000_000, false, 0).unwrap();
    assert_eq!(old.value_ns, 0);
    assert_eq!(store.get(first, 950_000).unwrap().value_ns, 50_000);
    let old = store.set(first, 0, 0, false, 950_000).unwrap();
    assert_eq!(old.value_ns, 50_000);
    assert_eq!(store.get(first, 2_000_000).unwrap().value_ns, 0);

    assert!(store.remove(first));
    assert!(!store.remove(first));
    assert!(store.get(first, 0).is_none());
    assert_eq!(store.alloc(CpuClockClass::Prof), Some(2));
}

#[test]
fn posix_timer_interval_bump_and_old_value_follow_cpu_samples() {
    let mut store = PosixTimerStore::new();
    let id = store.alloc(CpuClockClass::Sched).unwrap();
    store.set(id, 1_000_000, 5_000_000, false, 0).unwrap();

    let current = store.get(id, 5_500_000).unwrap();
    assert_eq!(current.interval_ns, 1_000_000);
    assert_eq!(current.value_ns, 500_000);

    let old = store
        .set(id, 2_000_000, 2_000_000, false, 5_500_000)
        .unwrap();
    assert_eq!(old.interval_ns, 1_000_000);
    assert_eq!(old.value_ns, 500_000);
    assert_eq!(store.get(id, 5_500_000).unwrap().value_ns, 2_000_000);
    assert_eq!(store.overrun(id), Some(0));
}

#[test]
fn interval_bump_consumes_the_delta_after_each_step() {
    let mut store = PosixTimerStore::new();
    let id = store.alloc(CpuClockClass::Sched).unwrap();
    store.set(id, 3, 5, true, 0).unwrap();

    assert_eq!(store.get(id, 9).unwrap().value_ns, 2);
    assert_eq!(store.get(id, 10).unwrap().value_ns, 1);
    assert_eq!(store.set(id, 0, 0, false, 11).unwrap().value_ns, 3);
}

#[test]
fn posix_timer_invalid_ids_and_zero_disarm_are_distinct() {
    let mut store = PosixTimerStore::new();
    assert!(store.get(99, 0).is_none());
    assert!(!store.remove(99));
    let id = store.alloc(CpuClockClass::Prof).unwrap();
    store.set(id, 1_000_000, 1_000_000, false, 0).unwrap();
    let old = store.set(id, 0, 0, false, 500_000).unwrap();
    assert_eq!(old.value_ns, 500_000);
    assert_eq!(store.get(id, 500_000).unwrap().interval_ns, 0);
    assert_eq!(store.get(id, 500_000).unwrap().value_ns, 0);
}
