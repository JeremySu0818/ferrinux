# SIGEV_NONE POSIX CPU timers — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`2174dded0fe4b395fef5e120c24d726c60154a5b`. This is a bounded timer lifecycle
unit, not a general POSIX timer, signal-delivery, scheduler, SMP, or Ferrinux
completion claim.

## Contract and counterexamples

Pinned `kernel/time/posix-timers.c:466-568` allocates a timer ID and copies it
to the user before the clock-specific create callback. CPU timer set/get uses
the same CPU samples as `clock_gettime`; `SIGEV_NONE` timers do not arm or queue
a signal. Invalid notification values fail before the created-ID copy, while a
bad CPU target fails after that copy and leaves the allocated ID visible.

The previous Rust image had no timer syscall implementation. A first lifecycle
attempt also copied the created ID before validating an invalid notification,
which was observably wrong. The matched probe checks both the return code and
the output ID so that ordering cannot be hidden by a simple errno comparison.

## Implementation

- `rust/kernel/task/src/posix_timer.rs` adds a dynamically owned timer registry,
  monotonically allocated positive IDs, CPU clock classes, interval/deadline
  state, old-value sampling, interval bumping, overrun state, and deletion.
  `Task` owns the store and resets it with task storage.
- `rust/kernel/syscall/src/lib.rs` adds x86-64 syscalls 222–226 with signed
  32-bit timer IDs and default `ENOSYS` sinks.
- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` implements checked 64-byte
  `sigevent` and 32-byte `itimerspec` import/export, timer create/set/get/
  overrun/delete paths, target validation, ID-copy ordering, and cleanup on
  failure. Only `SIGEV_NONE` CPU timers are claimed; signal-producing modes and
  common/dynamic clock producers remain explicit `ENOSYS` gaps.
- `rust/kernel/task/tests/posix_timer_tests.rs` covers ID allocation, relative
  and absolute deadlines, old values, interval bumping, zero/disarm, invalid
  IDs, and deletion without ID reuse.

## Completed verification

- Focused task/syscall/tick/timekeeping tests: **126 passed, 0 failed** across
  25 targets (`focused.log`).
- Final staged debug workspace `workspace-final.log.gz`: **2,699 passed, 0
  failed, 0 ignored** across 429 result rows. Final release workspace
  `workspace-release-final.log` and job `3c67f275c341` also passed **2,699/0**.
- Payload build job `b5279640be05` and verify job `4e66369434b9` passed on image
  `6321c50965fea145af4dfd46b22b69a9e09467e433dc5493720e01e1d98161a1`; see
  `build-final2.log`, `verify-final2.log`, and
  `dist/build-record-posix-none-timers-20270101.json`.
- The matched lifecycle probe has **56/56 non-timing fields matching**, including
  all **32 return-code/ID fields**. Four time-dependent nanosecond remainders
  are preserved explicitly in `differential.txt`; no return-code or ID field is
  open. Raw logs: `reference.log` and `rust.log`.
- The additional edge-order probe has **72/72 non-timing fields matching**,
  including all **45 return-code/ID fields**, old-output fault handling, null
  outputs, invalid IDs/timespecs, and interval overrun. Its five timing-dependent
  remainders are recorded in `differential.txt`; raw logs are `edge-reference.log`
  and `edge-rust.log`.
- Q35 matrix job `6fd0e32cf501` passed **20/20** on the final image, with all
  eight boots on attempt 1 and every comparison `DIFF-PASS` (`matrix-final2.log`
  and `matrix-final2/`).
- `task`, `kernel-syscall`, and `tick` Clippy pass (`clippy-task.log`,
  `clippy-syscall.log`, `clippy-tick.log`), and the new timer files pass
  rustfmt (`fmt-new-final.log`). Payload fmt current and clean baseline each
  retain the same five pre-existing hunks (`fmt-payload-final.log`,
  `fmt-payload-baseline-final.log`). Payload host Clippy current and clean
  baseline both exit 101 at the same no-std unwind error with the same three
  payload warnings (`clippy-payload-final.log`, `clippy-baseline-final.log`).
  Earlier notification-order and lint-fix attempts are preserved as
  `build-record-before-notify-fix.json` and
  `clippy-payload-before-lint-fix.log`.

## Remaining gaps

- Signal-producing notification modes, common and dynamic clock timer
  producers, signal delivery and restart, multi-thread/process-group expiry,
  and full scheduler context switching remain unimplemented.
- Tick-overlap/IRQ/steal adjustments, NOHZ, general task groups, migration/
  hotplug, and SMP remain open. Full `update_process_times` and the full
  Ferrinux rewrite are not closed by this unit.
