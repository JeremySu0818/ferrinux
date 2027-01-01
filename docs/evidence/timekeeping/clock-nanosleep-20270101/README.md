# clock_nanosleep common and alarm paths — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`19d474ef7a69f65e8ae00ce487e3f60b4c2fad80`. This is a **partial** syscall
unit. The full Ferrinux rewrite, `smp`, `dispatch`, and CPU-time timer work
remain open.

## Contract and counterexamples

Pinned `kernel/time/posix-timers.c:1382-1405` performs clock lookup and the
`kc->nsleep` capability check before `get_timespec64`, then `timespec64_valid`,
then the clock-specific sleep callback. `common_nsleep` and
`common_nsleep_timens` use `timespec64_to_ktime` and `hrtimer_nanosleep`;
relative realtime becomes monotonic in `hrtimer.c:1928-1934`. Alarm clocks use
`alarm_timer_nsleep` (`alarmtimer.c:765-805`), which checks the selected RTC,
rejects flags other than `TIMER_ABSTIME`, and requires `CAP_WAKE_ALARM`.

The initial Rust image had no syscall-230 dispatch case and returned `-ENOSYS`
for every probe. The matched reference established, among other cases:
relative monotonic 1 ms returns `0`; invalid clock ID returns `-EINVAL`; raw
clock 4 returns `-EOPNOTSUPP`; process clock 2 reaches the user copy; absolute
calls ignore `rmtp`; high clock/flag bits narrow to `i32`; alarm clocks 8/9
sleep successfully; and unknown alarm flags return `-EINVAL`.

The final non-hanging differential is in `differential-final.txt`: **37 fields,
35 MATCH, 2 OPEN**. The two open fields are `PROCESS_ZERO` and
`PROCESS_BAD_FLAG` (reference `0`, Rust `-ENOSYS`). They are not normalized or
counted as passes. A separate extended reference probe containing
`PROCESS_1MS` timed out after 180 s (`reference-extended.log`); no wall-clock
or jiffies substitute was used for CPU-time sleep.

## Implementation

- `rust/kernel/syscall/src/lib.rs` adds syscall 230, clock IDs and errno,
  signed argument narrowing, and `clock_nanosleep_precheck`. Invalid IDs and
  known clocks without an `nsleep` callback fail before the sink/user copy.
- `rust/kernel/time/timekeeping/src/lib.rs` adds the exact sleep-domain
  `timespec64_valid` predicate (without the `settod` upper bound) and the
  pinned `ktime_add_safe` overflow fallback. The earlier conversion clamps
  remain intact.
- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` shares a checked 16-byte
  unaligned user-timespec importer between `nanosleep` and syscall 230. Common
  clocks use live timekeeper readers and bounded jiffy chunks, re-reading the
  selected clock so absolute requests observe clock changes and large requests
  are not truncated. Relative realtime uses monotonic; absolute requests use
  their original clock. Time-namespace adjustment is identity in this
  root-namespace init model.
- The same file derives alarm RTC selection from the live RTC/device model
  (`feature_alarm`, registration, and parent `can_wakeup`/`wakeup_ws`), checks
  flags and `CAP_WAKE_ALARM` in pinned order, and sleeps on realtime or
  boottime. `rust/kernel/task/src/lib.rs` supplies `CAP_WAKE_ALARM` (35).
- CPU-time and negative CPU-clock callbacks still return explicit `-ENOSYS`
  after generic copy/validation. No CPU-time success is fabricated.

## Completed checks

From `rust/`, with `CARGO_BUILD_JOBS=24`:

- Focused syscall, timekeeping, and task tests after the alarm follow-up:
  **113 passed, 0 failed** across 20 targets (`focused.log`; the full
  workspace logs are authoritative).
- Staged debug workspace `workspace-alarm.log.gz`: **2,688 passed, 0 failed,
  0 ignored** across 426 targets, with the expected six staged Rust object IDs.
- Full release workspace job `476d034f2a81`: **2,688 passed, 0 failed, 0
  ignored** across 426 targets (`workspace-release-alarm.log` and receipt).
- `cargo fmt --check` and `cargo clippy --all-targets` pass for
  `kernel-syscall`, `timekeeping`, and `task` (`fmt.log`, `clippy.log`).
- Payload build job `d2c8c67ea4db` and verify job `cc7e7668cbfd` exited 0.
  Image `dist/ferrinux-mb1-x86_64.bin` SHA256 is
  `e436fe1e1b9bd22b4dc756151e3c2ca2fe3352b567c67509907f631e8c541d84`;
  see `build-alarm.log`, `verify-alarm.log`, and
  `dist/build-record-clock-nanosleep-alarm-20270101.json`.
- Final non-hanging Rust probe job `265c9ad99906` and capability probe job
  `c57275542c30` exited 0. The capability probe matches the pin: `setuid(1000)`
  succeeds and the following alarm sleep returns `-EPERM` (`-1`), followed by
  clean debug-exit shutdown (`cap-rust.log`, `cap-reference.log`).
- Timing jobs `d49967f5632d` and `6947a9de78c1` measured the same 5 ms
  monotonic/realtime-alarm/boottime-alarm requests on both kernels. All six
  calls returned `0`; TSC deltas are preserved in `timing.txt` and raw logs,
  consistent with sleeping plus timer/scheduling overhead. Exact timing
  parity is not claimed.
- Final Q35 matrix job `729d13337313` exited 0 with **20/20 checks passing**.
  All eight boots reached the model on attempt 1; all comparisons are
  `DIFF-PASS`, and every metadata records the same image hash. Raw output is
  under `matrix-alarm/` with `matrix-alarm-job.json`.

Payload host Clippy and fmt were also compared with a scratch archive of the
committed clean base. Both current and baseline payload Clippy stop at the
same host no-std panic-unwind error and emit the same three payload warnings;
payload fmt has the same five pre-existing diffs at lines 7656, 7670, 7682,
8239, and 8333. Neither reports the new code. These host checks are recorded
as failures/limitations, not passes (`clippy-payload.log`,
`clippy-baseline.log`, `fmt-payload.log`, `fmt-payload-baseline.log`). The
initial baseline attempt without generated metadata is retained separately as
`clippy-baseline-missing-gen.log` and is not used for comparison.

`python3 tools/tests/dependencies.py dispatch task` and
`python3 tools/tests/dependencies.py --reopen dispatch task` left all affected
rows `recheck` with no register diff. The map-only timekeeping unit is not a
registered dependency ID; no dependency transition was invented.

## Remaining gaps

- Process-CPU and other negative CPU-clock sleeps lack real CPU-time task and
  timer producers. Valid requests remain `-ENOSYS`; the two open differential
  fields and the `PROCESS_1MS` reference timeout remain unresolved.
- Normal alarm sleeps use the existing live-clock deadline loop. Full
  alarmtimer queueing, RTC alarm programming, suspend/resume wakeup, and RTC
  hotplug behavior are not implemented or claimed.
- Absolute future deadlines, signal interruption/remainder copyout, time
  namespaces, and general scheduler/SMP behavior are not covered by the
  epoch/relative probes. `clock_gettime` is not added by this unit.
- The earlier partial workspace/image records are retained alongside the final
  `alarm` records. No full timekeeping, `clock_nanosleep`, or Ferrinux
  completion claim is made.
