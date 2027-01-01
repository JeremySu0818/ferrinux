# Timespec conversion boundary repair — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`2bb9a904e4933a57014a7ae11b1c605c0a0ae98b`. The full Ferrinux rewrite and the
active `smp` recheck remain incomplete.

## Contract and counterexample

Pinned `include/linux/time64.h:30-33,135-145` defines `timespec64_to_ns` with
upper and lower `KTIME_SEC_*` clamps. Pinned
`include/linux/ktime.h:36-42,69-72` defines `timespec64_to_ktime` through
`ktime_set`, which has only the upper clamp. The Rust helpers previously
wrapped the seconds multiplication instead of applying those boundaries.

The distinguishing input is `sec = KTIME_SEC_MAX + 1`, `nsec = 0`:
`timespec64_to_ns` must return `KTIME_MAX`, while the old wrapping result was
`-9223372036709551616`. The lower boundary uses `sec = KTIME_SEC_MIN - 1` and
must return `KTIME_MIN`. The upper `timespec64_to_ktime` case must also return
`KTIME_MAX`; the negative path must not acquire the `timespec64_to_ns` lower
clamp. The conversion owner remains the timekeeping helper; no caller state or
ownership rule changes.

The regression `timespec_conversion_saturates_at_ktime_limits` is in
`rust/kernel/time/timekeeping/tests/timekeeping_tests.rs`. Its red result is
preserved in `before.log`; the fixed debug and release runs are
`timekeeping-debug.log` and `timekeeping-release.log`.

## Repair

`rust/kernel/time/timekeeping/src/lib.rs` adds the pinned `KTIME_MAX`,
`KTIME_MIN`, `KTIME_SEC_MAX`, and `KTIME_SEC_MIN` boundaries. It clamps
`timespec64_to_ns` at both ends and `timespec64_to_ktime` at the upper end,
retaining the existing wrapping arithmetic for the remaining inputs. The
ordinary-value control remains in the regression.

The affected callers were reviewed in both trees: `tk_set_wall_to_mono`,
`timekeeping_init` persistent-clock validation, and the x86 init-state check in
`rust/arch/x86/kernel/kernel-x86-64/src/main.rs`. They all consume the same
pinned conversion semantics. No dependency-register row exists for the map
unit `crate-time-timekeeping`; both dependency preview commands reported an
unknown ID, so no register transition was fabricated. The actual caller review
above is the dependency impact check for this arithmetic repair.

## Completed checks

From `rust/`, with `CARGO_BUILD_JOBS=24`:

- Focused crate debug and release tests: **17 passed, 0 failed, 0 ignored** in
  each profile (`timekeeping-debug.log`, `timekeeping-release.log`).
- `cargo fmt --check -p timekeeping` and
  `cargo clippy --locked -p timekeeping --all-targets` passed (`fmt.log`,
  `clippy.log`).
- Staged workspace exercise: **2,685 passed, 0 failed, 0 ignored** across 426
  targets (`workspace.log.gz`). Its header records the base, pin, and both
  staged Rust object IDs.
- Full release workspace job `b192da85da49` exited 0 with **2,685 passed, 0
  failed, 0 ignored** across 426 targets (`workspace-release.log` and
  `workspace-release-job.json`).
- Payload build job `f06dc65592b1` exited 0. `xtask verify` job
  `6669f1c3d325` exited 0. The exact image is
  `dist/ferrinux-mb1-x86_64.bin`, SHA256
  `d0a6726996294883ed0c06af4f4136027a06d80704679fa9b71c91e49aba2fc0`;
  see `build.log`, `verify.log`, their job receipts, and
  `dist/build-record-timespec-conversion-20270101.json`.
- Fresh Q35 matrix job `4e8260be90a3` exited 0 with **20/20 checks passing**.
  All eight boots reached the model on attempt 1; every comparison is
  `DIFF-PASS`, and every boot metadata records the same image hash. Raw logs,
  comparisons, attempts, and the job receipt are under `matrix/` and
  `matrix-job.json`.

## Remaining gaps

This is a host arithmetic regression plus payload/boot verification, not proof
of every live timekeeping caller or clock transition. In particular,
`clock_nanosleep` (syscall 230) is still unimplemented: the current Rust probe
returns `-ENOSYS`, while the pinned reference returns `0` for the same relative
`CLOCK_MONOTONIC` request. Real scheduler, timer, and matched live-clock
differential coverage remains open. The general Ferrinux rewrite is not
complete.
