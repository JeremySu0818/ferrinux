# Monotonic, wrap-free reentrant CPU-time accounting

Pinned Linux `kernel/sched/fair.c` (`update_curr`) and `kernel/sched/core.c`
(`task_sched_runtime`) ignore non-positive deltas (`now <= exec_start`) and
observe consistent `(exec_start, sum_exec_runtime)` snapshots.

Previously `CpuAccounting::cpu_times_unlocked` computed
`now.wrapping_sub(exec_start)` and loaded `exec_start` and `sum_exec_runtime`
separately while `account_delta` updated `exec_start` via CAS before
`sum_exec_runtime.fetch_add`. A stale caller timestamp after a tick or wakeup
wrapped `sum_exec_runtime` to ~`u64::MAX` (~584 years), and concurrent ticks
and reads observed backwards jumps (`0 < 10`) or double-counted deltas.

Tracking the invariant on-CPU offset `runtime_bias = exec_start - sum_exec_runtime`
lets both `account_delta` and `cpu_times_unlocked` compute
`sum_exec_runtime.max(now.saturating_sub(runtime_bias))` without locks,
wraparound, double-counting, or backwards jumps, and keeps redundant
`set_on_cpu(now, true)` transitions continuous.

Both new regressions fail on the base (`base-fail.log` in `run.tar.gz`) and
pass in both debug and release after repair. `cargo fmt --check -p task` and
`cargo clippy --locked -p task --all-targets -- -D warnings` pass cleanly.
Staged workspace exercise (`workspace.log.gz`) passes 2,805/0. Payload build
and verify (`e0716746b7728e6b0c471e2353ee55a57924bff8568dba0f47afd93c24c49e0e`)
and all 20/20 Q35 boot comparisons pass on attempt 1.
