# CPU-time accounting producer — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`4f59f018515e9f9e8088e77e5e3c3adc4ec8ad2a`. This is a bounded timekeeping
and task-accounting unit, not a full scheduler or Ferrinux completion claim.

## Contract and counterexamples

Pinned `kernel/time/posix-cpu-timers.c:194-227,358-378` samples PROF as
`utime + stime`, VIRT as `utime`, and SCHED as `task_sched_runtime`.
The reference configuration has `CONFIG_TICK_CPU_ACCOUNTING=y`,
`CONFIG_HZ=1000`, and no generic virtual CPU accounting, so raw user/system
counters are tick-produced while scheduler runtime includes the current
on-CPU interval. `kernel/time/tick-common.c:86-103` calls
`update_process_times(user_mode(get_irq_regs()))` after the wall-time update.

The initial Rust image returned `-ENOSYS` for process/thread and valid negative
CPU-clock reads. A first accounting attempt also charged continuous deltas to
raw user/system time and charged common sleep waits to the task. The matched
5 ms sleep probe and controlled user-busy probe distinguish those errors from
the pinned behavior. Early timer ticks must not read an unpublished accounting
producer or borrow a task slot during boot.

## Implementation

- `rust/kernel/task/src/lib.rs` adds per-task raw `utime`/`stime`, continuous
  `sum_exec_runtime`, execution-interval and on-CPU state, a fail-closed
  publication gate, periodic tick charging, and explicit sleep enter/exit
  transitions. Raw counters change only on real ticks; scheduler runtime
  samples the current interval. Descheduled waits and their ticks do not add
  task CPU time.
- `rust/kernel/time/tick/src/lib.rs` adds additive process-time callback forms
  while preserving the existing tick API for other callers. The callback runs
  at the pinned tick boundary, including periodic catch-up invocations.
- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` decodes the live IRQ
  `pt_regs.cs` for `user_tick`, wires the callback to the task producer, and
  uses the sampled values for `clock_gettime` process/thread and valid negative
  CPU clocks. Syscall and initial-user transitions commit scheduler runtime;
  sleep and initialization transitions are IRQ-bracketed against reentrant
  task-slot access. Dynamic POSIX clocks and CPU-time sleep remain explicit
  gaps.
- `rust/kernel/task/tests/cpu_accounting_tests.rs` covers the raw/continuous
  split and descheduled ticks. `rust/kernel/time/tick/tests/process_time_tests.rs`
  covers callback order and the non-do-timer CPU case.

## Completed verification

- Focused task/tick/syscall/timekeeping tests: **121 passed, 0 failed** across
  24 targets (`focused.log`).
- Final staged debug workspace `workspace-final4.log.gz`: **2,694 passed, 0
  failed, 0 ignored** across 428 result rows. Final release workspace
  `workspace-release-final4.log` and job `7afe0d0d9978` also passed **2,694/0**.
- `task` and `tick` Clippy pass (`clippy-task.log`, `clippy-tick.log`). New-file
  rustfmt passes (`fmt-new.log`). Payload fmt current and clean baseline each
  retain the same five pre-existing hunks (`fmt-payload.log`,
  `fmt-payload-baseline.log`). Full tick-crate fmt retains pre-existing
  `tick_setup_tests.rs` debt; neither log mentions the new test
  (`fmt-tick-crate.log`, `fmt-tick-crate-baseline.log`).
- Payload build job `8d0fc8a1490a` and verify job `29f2fd1623d3` passed on image
  `0e58b9ae16984d4cf83210316f1e5eaf03cee7f08918008e10b3c12958d57904`;
  see `build-final4.log`, `verify-final4.log`, and
  `dist/build-record-cpu-accounting-20270101.json`.
- Matched reference/Rust probes are in `differential.txt` with raw logs and
  initramfs hashes. All probed return codes match, including process/thread and
  current/PID1 negative CPU clocks. PROF/VIRT samples are 1 ms-quantized on both
  sides; SCHED remains nanosecond-resolution. The controlled user busy interval
  advanced VIRT by 11 ms on both sides, and neither side charged the full 5 ms
  sleep. Exact small timing deltas are not claimed equal.
- Payload host Clippy current and valid clean-baseline runs both exit 101 at
  the same host no-std unwind error with the same three payload warnings; no
  new diagnostic names the changed accounting code (`clippy-payload.log`,
  `clippy-baseline2.log`). The earlier baseline attempt missing generated
  metadata is preserved separately and is not used as a comparison.
- Fresh Q35 matrix job `e97a5e1dacb6` passed **20/20** on the final image, with
  all eight boots on attempt 1 and every comparison `DIFF-PASS`
  (`matrix-final4.log`, `matrix-final4/`). The earlier job `6bcd6c0731f9`
  failed **16/20** because `flag4096` stalled in SeaBIOS without a completion
  marker; its complete raw evidence is preserved in `matrix-final3/` and
  `matrix-final3-job.json`.

## Remaining gaps

- Process/thread and negative CPU-clock `clock_nanosleep` still return
  explicit `-ENOSYS`; POSIX CPU timer expiry and scheduler context switching
  are not implemented. No wall-clock or jiffies substitute is used for them.
- The rest of `update_process_times` (local timers, RCU, scheduler, POSIX CPU
  timers), tick-overlap/IRQ/steal adjustments, NOHZ, dynamic POSIX clocks,
  general task groups, migration/hotplug, and SMP remain open.
- Full Ferrinux rewrite and the existing `smp`/`dispatch` dependency gates are
  not closed by this unit.
