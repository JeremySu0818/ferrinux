# `task::poll_grace_period_impl` Active Task ID Walk Fix (`task-rcu-walk-20270101`)

## Contract and Root Cause

- Commit `abfe420a24da` (`feat(task): publish init current identity`) added a
  separately published userspace init slot `G_INIT_TASK` at synthetic task ID
  `NUM_TASKS` (`4`), while idle/oracle slots occupy `0..nr_tasks().max(1)` in
  `G_TASK_POOL`. `valid_task_id`, `cpu_slot`, `task_mut`, and `entry_task` all
  address `G_INIT_TASK` via `NUM_TASKS`.
- However, `poll_grace_period_impl` (`rust/kernel/task/src/lib.rs:1375,1383`)
  walked `for i in 0..task_count()`, where
  `task_count() = nr_tasks().max(1) + usize::from(init_published())`.
- Whenever `nr_tasks() < NUM_TASKS` (`1`, `2`, or `3` — e.g., non-4-CPU boot
  rosters) and `init_published()` was true:
  1. `0..task_count()` yielded `i = nr_tasks()`, which failed
     `valid_task_id(i)` and immediately panicked in `task_cpu(i)` with
     `"task id out of range"`.
  2. `NUM_TASKS` (`G_INIT_TASK`) was never visited, so neither offline-CPU
     validation nor `gp.note_context_switch` observed an active RCU reader in
     the published init task.

## Fix

- Added `active_task_ids(idle_count, include_init)` in
  `rust/kernel/task/src/lib.rs`, yielding `(0..idle_count).chain(include_init.then_some(NUM_TASKS))`.
- Captured `idle_count = nr_tasks().max(1)` and `include_init = init_published()`
  once under the grace-period driver guard in `poll_grace_period_impl`, and
  iterated `active_task_ids(idle_count, include_init)` in both the pre-mutation
  CPU-online validation loop and the `note_context_switch` loop.

## Verification Evidence

- Base HEAD: `58a05f1f0f1e087b6925e86b9940f5394e71b5e1`
- Red -> green regression test (`rust/kernel/task/tests/init_identity.rs`):
  - Before fix: `init_rcu_reader_blocks_grace_period_when_idle_pool_is_smaller_than_num_tasks`
    panicked at `kernel/task/src/lib.rs:1205:5: task id out of range`.
  - After fix: `init_rcu_reader_blocks_grace_period_across_all_idle_pool_sizes`
    verifies all `n in 1..=NUM_TASKS` (offline-CPU rejection before mutating
    `wait`/`blkd_tasks`, active init RCU reader blocking the GP until
    `rcu_read_unlock`, and idle-slot reader control).
- Crate verification:
  - `rustfmt --check rust/kernel/task/src/lib.rs rust/kernel/task/tests/init_identity.rs`
  - `cargo clippy --manifest-path rust/kernel/task/Cargo.toml --lib --test init_identity -- -D warnings`
  - `cargo test --manifest-path rust/kernel/task/Cargo.toml` (debug & release, all tests pass)
  - Dependent consumers: `xarray --test mutation_tests` (18/18) and
    `slub --test grace_reader` (1/1).
- Build & image verification (`job-2998fedaa5d1.txt`, `build-verify-2.log.gz`,
  `dist/build-record-task-rcu-walk-20270101.json`; failed invocation attempts
  `job-2dd868855e17.txt`/`build-verify-attempt1.log.gz` and `job-e2f587443473.txt`
  preserved):
  - Candidate image SHA-256: `7f57e27207604f25d9f7c8de5b28eaa24efbe553ec15aeb2783712c21e069702`
- Workspace exercise (`job-e374a1f4b3ce.txt`, `exercise-job.log.gz`,
  `workspace.log.gz`): 2,619 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`job-7c3e52b3a3df.txt`, `matrix.log.gz`, `matrix.tar.gz`) on
  pinned QEMU 11.1.4: 20/20 passed on attempt 1 (zero retries).

## Remaining Gaps

- General scheduler, task creation (`fork`/`clone`), CPU migration, PID
  namespaces, and SMP RCU/SLUB obligations remain open (`smp`, `task`, `grace`).
