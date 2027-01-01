use task::Task;

const TICK: u64 = 1_000_000;

#[test]
fn cpu_accounting_separates_tick_time_from_scheduler_runtime() {
    let mut task = Task::new();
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
    let mut task = Task::new();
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
