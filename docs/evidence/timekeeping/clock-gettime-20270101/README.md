# clock_gettime and absolute-future coverage — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`2b9ecee346787b559bcb4de67690c70e0d13c98c`. This is a partial timekeeping
syscall unit. CPU-time producers, dynamic POSIX clocks, and the general
scheduler/SMP obligations remain open.

## Contract and counterexample

Pinned `kernel/time/posix-timers.c:1141-1156` looks up the clock, calls its
`clock_get_timespec` callback, and only after a successful callback attempts
`put_timespec64`; an invalid clock returns `-EINVAL`, and a failed output copy
returns `-EFAULT`. The pinned configuration has `CONFIG_POSIX_AUX_CLOCKS`
disabled, so index 10 and positive IDs above 11 are invalid. Negative IDs
reach dynamic or CPU-clock target validation.

The initial Rust image returned `-ENOSYS` for every syscall-228 probe and
skipped both absolute-future sleeps. The pin returned successful timespecs for
realtime, monotonic, raw, coarse realtime/coarse monotonic, boottime, both
alarm clocks, and TAI; invalid/null and negative-ID cases also matched the
source-derived error order. The final differential is in `differential.txt`.
Its only open return-code fields are `GET_PROCESS` and `GET_THREAD` (reference
`0`, Rust `-ENOSYS`), because the Rust task model still lacks CPU-time state.

## Implementation

- `rust/kernel/syscall/src/lib.rs` adds syscall 228, `clock_gettime_precheck`,
  signed clock narrowing, and sink dispatch. Invalid positive IDs fail before
  the sink; negative IDs retain target-specific handling.
- `rust/kernel/time/timekeeping/src/lib.rs` adds `ktime_get_coarse_ts64`, the
  pinned coarse-realtime plus `wall_to_monotonic` normalization. Existing live
  realtime, monotonic, raw, boottime, and TAI readers are reused.
- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` selects the clock value,
  checks alarm RTC state, validates negative CPU targets, and copies the
  native 16-byte timespec only after a successful callback and a checked
  writable user range. Valid CPU-time reads remain explicit `-ENOSYS`; dynamic
  CLOCKFD lookup and invalid targets return `-EINVAL` without output writes.
- The same live clock readers now drive absolute-future `clock_nanosleep`
  probes, including realtime alarm deadlines.

## Completed checks

From `rust/`, with `CARGO_BUILD_JOBS=24`:

- Focused syscall, timekeeping, and task tests: **114 passed, 0 failed** across
  20 targets (`focused.log`).
- Staged debug workspace `workspace-final.log.gz`: **2,689 passed, 0 failed,
  0 ignored** across 426 targets. Full release workspace job `299e9c290945`
  also passed **2,689/0** (`workspace-release-final.log` and receipt).
- `cargo fmt --check` and `cargo clippy --all-targets` pass for
  `kernel-syscall`, `timekeeping`, and `task` (`fmt.log`, `clippy.log`).
- Payload build job `7decf9fc1940` and verify job `8ee0a6cb97ac` exited 0.
  Image `dist/ferrinux-mb1-x86_64.bin` SHA256 is
  `a4971972ff214b07d0d5f38f6e99c96a6c0939ff7669333312037d925cb457e0`;
  see `build.log`, `verify.log`, and
  `dist/build-record-clock-gettime-20270101.json`.
- Matched Rust probe job `11e3dbe3655f` exited 0. All timekeeping-backed
  `clock_gettime` return codes and both absolute-future sleep results match
  the pin. Absolute-future TSC deltas are reference `19240936`/`19951962` and
  Rust `19693894`/`21220734` for monotonic/alarm respectively; exact timing
  equality is not claimed. Raw logs and `differential.txt` are preserved.
- Final Q35 matrix job `88a108473650` exited 0 with **20/20 checks passing**.
  All eight boots reached the model on attempt 1; every comparison is
  `DIFF-PASS`, and every metadata records the same image hash. Raw output is
  under `matrix/` with `matrix-job.json`.

Payload host Clippy and fmt were compared with a scratch archive of the clean
committed base. Both stop at the same host no-std panic-unwind error and emit
the same three payload warnings; payload fmt has the same five pre-existing
hunks at lines 7656, 7670, 7682, 8239, and 8333. Neither reports the new code.
These are recorded as failed host checks/limitations, not passes
(`clippy-payload.log`, `clippy-baseline.log`, `fmt-payload.log`, and
`fmt-payload-baseline.log`).

`python3 tools/tests/dependencies.py dispatch` and
`python3 tools/tests/dependencies.py --reopen dispatch` left the affected row
`recheck` with no register diff.

## Remaining gaps

- Process-CPU, thread-CPU, and valid negative CPU-clock reads still need real
  task CPU-time producers; their valid requests remain `-ENOSYS`. The related
  CPU-time `clock_nanosleep` cases and the reference `PROCESS_1MS` timeout
  remain open as well.
- Dynamic POSIX clock descriptor/device behavior, full scheduler and SMP
  parity, signal interruption/remainder handling, and time namespaces are not
  implemented or claimed. Absolute-future monotonic and alarm sleeps are now
  covered; other clock-specific and hardware cases remain untested.
- No full `clock_gettime`, `clock_nanosleep`, timekeeping, or Ferrinux
  completion claim is made.
