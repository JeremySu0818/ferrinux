fn main() {
    task::boot_task_pool(2);
    task::create_init_task().unwrap();
    println!("initial current_pid={} current_cpu={} cur_id={}", task::current().pid, task::current_cpu(), task::cur_id());
    task::set_current_on_cpu(0, 1);
    println!("cpu1_switch current_pid={} current_cpu={} cur_id={} init_cpu={} idle_cpu={}", task::current().pid, task::current_cpu(), task::cur_id(), task::task_cpu(task::NUM_TASKS), task::task_cpu(0));
    task::set_current_on_cpu(task::NUM_TASKS, 0);
    println!("cpu0_return current_pid={} current_cpu={} cur_id={} init_cpu={} idle_cpu={}", task::current().pid, task::current_cpu(), task::cur_id(), task::task_cpu(task::NUM_TASKS), task::task_cpu(0));
}
