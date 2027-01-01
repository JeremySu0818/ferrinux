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
