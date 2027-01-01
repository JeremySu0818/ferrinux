# CPU-time nanosleep producer — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`33933ea4f566a3105454cc6ea43e10e1a3820a12`. This is a bounded CPU-time sleep
unit, not a general POSIX timer, scheduler, SMP, or Ferrinux completion claim.

## Contract and counterexamples

Pinned `kernel/time/posix-cpu-timers.c:1544-1661` creates a temporary CPU
timer, arms its absolute CPU deadline, marks the task interruptible, and
schedules it. Zero and already-expired requests fire immediately. A future
single-task request can remain blocked because the descheduled task cannot
advance its own CPU clock. `update_process_times` checks expiry from the same
CPU samples used by `clock_gettime`.

The previous Rust image returned `-ENOSYS` for every process/negative CPU
sleep, including zero and bad-flag zero requests. The distinguishing cases are
`PROCESS_ZERO` (must return 0) and `PROCESS_1MS` (must not return a synthetic
success or become a wall-clock delay). The matched probes below preserve both
outcomes.

## Implementation

- `rust/kernel/task/src/lib.rs` adds a typed `CpuClockClass` and per-task
  nanosleep deadline, armed/fired state, arm/disarm operations, and tick-driven
  expiry checks. Raw user/system counters remain tick-quantized; scheduler
  runtime remains continuous. Descheduled ticks do not advance task CPU time.
- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` shares the CPU clock sample
  between `clock_gettime` and sleep, validates current per-thread and bad
  targets, computes relative/absolute deadlines with wrapping CPU-time
  arithmetic, and returns immediately for zero or expired requests. Future
  requests arm the timer, mark the task off-CPU, enable timer interrupts, and
  wait for the tick-driven fired flag. No wall-clock or jiffies deadline is
  substituted.
- `rust/kernel/task/tests/cpu_accounting_tests.rs` covers deadline firing,
  disarm cleanup, and the prohibition on firing while descheduled.

## Completed verification

- Focused task/tick/syscall/timekeeping tests: **123 passed, 0 failed** across
  24 targets (`focused.log`).
- Staged debug workspace `workspace.log.gz`: **2,696 passed, 0 failed, 0
  ignored** across 428 result rows. Release workspace `workspace-release.log`
  and job `ac91ed8c9595` also passed **2,696/0**.
- Payload build job `adb07e8e42e5` and verify job `953e002ee5e0` passed on image
  `7ae2a4077c8fddf67332a1ae7d3c7156646e71d51df0d9d5ed09930ee6b8ebbc`; see
  `build3.log`, `verify.log`, and
  `dist/build-record-cpu-nanosleep-20270101.json`. The two earlier helper
  placement/call build failures are preserved as `build-failed1-job.json` and
  `build-failed2-job.json` with their logs.
- The immediate matched probe has **38/38 return-code fields matching**,
  including zero/bad-flag zero success, expired requests, valid negative process
  clocks, invalid targets, and error ordering. The future probe times out on
  both kernels after only the start marker. See `differential.txt`,
  `immediate-reference.log`, `immediate-rust.log`, `future-reference.log`, and
  `future-rust.log`.
- Q35 matrix job `86d277d784d3` passed **20/20** on the final image, with all
  eight boots on attempt 1 and every comparison `DIFF-PASS` (`matrix.log` and
  `matrix/`).
- `task` and `tick` Clippy pass (`clippy-task.log`, `clippy-tick.log`), and the
  new test passes rustfmt (`fmt-test.log`). Payload fmt current and clean
  baseline each retain the same five pre-existing hunks (`fmt-payload.log`,
  `fmt-payload-baseline.log`). Payload host Clippy current and clean baseline
  both exit 101 at the same no-std unwind error with the same three payload
  warnings (`clippy-payload.log`, `clippy-baseline.log`).

## Remaining gaps

- General POSIX CPU timer creation, signal delivery, multi-thread/process-group
  expiry, signal restart and remainder handling, and full scheduler context
  switching remain unimplemented. The future single-task probe intentionally
  demonstrates blocking, not a complete timer-family implementation.
- Tick-overlap/IRQ/steal adjustments, NOHZ, dynamic POSIX clocks, general task
  groups, migration/hotplug, and SMP remain open. Full `update_process_times`
  and the full Ferrinux rewrite are not closed by this unit.
