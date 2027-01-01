use task::{CpuClockClass, Task};

const TICK: u64 = 1_000_000;

#[test]
fn cpu_accounting_separates_tick_time_from_scheduler_runtime() {
    let task = Task::new();
    assert_eq!(task.cpu_times(100), None);
    task.init_cpu_accounting(100);
    assert_eq!(task.cpu_times(150), Some((0, 0, 50)));

    task.set_user_mode(150, true);
    assert!(task.user_mode());
    task.account_process_tick(160, true, TICK);
    task.set_user_mode(170, false);
    assert!(!task.user_mode());
    task.account_process_tick(180, false, TICK);

    assert_eq!(task.cpu_times(200), Some((TICK, TICK, 100)));
}

#[test]
fn cpu_accounting_ignores_ticks_while_descheduled() {
    let task = Task::new();
    task.init_cpu_accounting(100);
    task.set_on_cpu(150, false);
    assert_eq!(task.cpu_times(200), Some((0, 0, 50)));

    task.account_process_tick(200, false, TICK);
    assert_eq!(task.cpu_times(200), Some((0, 0, 50)));

    task.set_on_cpu(250, true);
    task.set_user_mode(300, true);
    task.account_process_tick(300, true, TICK);
    assert_eq!(task.cpu_times(350), Some((TICK, 0, 150)));
}

#[test]
fn cpu_nanosleep_fires_at_the_cpu_deadline_and_disarms() {
    let task = Task::new();
    task.init_cpu_accounting(100);
    task.arm_cpu_nanosleep(TICK, CpuClockClass::Virt);

    assert!(!task.account_process_tick(110, false, TICK));
    assert!(task.account_process_tick(120, true, TICK));

    task.disarm_cpu_nanosleep();
    assert!(!task.account_process_tick(130, true, TICK));
}

#[test]
fn cpu_nanosleep_does_not_fire_while_descheduled() {
    let task = Task::new();
    task.init_cpu_accounting(100);
    task.arm_cpu_nanosleep(TICK, CpuClockClass::Sched);
    task.set_on_cpu(110, false);

    assert!(!task.account_process_tick(1000, false, TICK));
    task.set_on_cpu(1100, true);
    assert!(!task.account_process_tick(1100, false, TICK));
}

#[test]
fn tick_during_current_task_guard_does_not_reborrow_the_slot() {
    task::boot_task_pool(1);
    task::create_init_task().unwrap();
    task::init_current_cpu_accounting(0).unwrap();
    let _guard = task::current_task_mut().unwrap();

    assert_eq!(task::account_current_process_tick(1, false, 1), Ok(false));
    assert_eq!(
        task::current_cpu_times(1).unwrap(),
        Some((0, 1, 1)),
        "the IRQ tick must commit without waiting for the syscall guard"
    );
}

#[test]
fn stale_timestamp_after_tick_or_wakeup_never_wraps_cpu_time() {
    let task = Task::new();
    task.init_cpu_accounting(100);
    task.set_on_cpu(120, false);
    task.set_on_cpu(200, true);

    // Reader sampled `now = 150` before the wakeup/tick moved `exec_start` to 200.
    // Pinned Linux ignores non-positive deltas; wrapping subtraction would turn
    // this into ~584 years (u64::MAX - 29).
    assert_eq!(task.cpu_times(150), Some((0, 0, 20)));

    // Same invariant when a tick advances `exec_start` past the caller's sample.
    task.account_process_tick(260, false, TICK);
    assert_eq!(task.cpu_times(210), Some((0, TICK, 80)));
    assert_eq!(task.cpu_times(260), Some((0, TICK, 80)));
    assert_eq!(task.cpu_times(300), Some((0, TICK, 120)));

    // Redundant on-CPU transition preserves accumulated runtime and continuity.
    task.set_on_cpu(320, true);
    assert_eq!(task.cpu_times(350), Some((0, TICK, 170)));
}

#[test]
fn concurrent_tick_and_cpu_times_reads_remain_monotonic_and_bounded() {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Arc;

    let task = Arc::new(Task::new());
    task.init_cpu_accounting(1_000);
    let clock = Arc::new(AtomicU64::new(1_000));
    let done = Arc::new(AtomicBool::new(false));

    let writer_task = Arc::clone(&task);
    let writer_clock = Arc::clone(&clock);
    let writer_done = Arc::clone(&done);
    let writer = std::thread::spawn(move || {
        for _ in 0..20_000 {
            let now = writer_clock.fetch_add(10, Ordering::AcqRel) + 10;
            writer_task.account_process_tick(now, false, 1);
        }
        writer_done.store(true, Ordering::Release);
    });

    let mut prev_sched = 0u64;
    while !done.load(Ordering::Acquire) {
        let now = clock.load(Ordering::Acquire);
        let (_, _, sched) = task.cpu_times(now).unwrap();
        let max_possible = clock.load(Ordering::Acquire).saturating_sub(1_000);
        assert!(
            sched >= prev_sched,
            "scheduler CPU time went backwards: {sched} < {prev_sched}"
        );
        assert!(
            sched <= max_possible,
            "scheduler CPU time exceeded elapsed monotonic time (double-counted or wrapped): {sched} > {max_possible}"
        );
        prev_sched = sched;
    }

    writer.join().unwrap();
    let final_now = clock.load(Ordering::Acquire);
    assert_eq!(task.cpu_times(final_now).unwrap().2, final_now - 1_000);
}
