# clock_getres — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`4f3903882d5b3dbdca68cd9c2edd21245d21ac50`. This is a partial timekeeping
syscall unit; CPU-time sleep/gettime producers and the general rewrite remain
open.

## Contract and counterexample

Pinned `kernel/time/posix-timers.c:1261-1276` looks up the clock, calls its
`clock_getres` callback, and only writes the result when `tp` is non-null. A
null output pointer therefore succeeds after a successful callback. Common
hrtimer/coarse clocks use the low-resolution tick value in this boot; SCHED
CPU clocks use nanosecond resolution, while other CPU clock types use the tick
value. Invalid clocks and failed target lookups fail before output.

The first Rust red attempt timed out in SeaBIOS and is retained only as a
failed boot attempt (`rust-before-timeout.*`). A clean retry on the unchanged
image produced `-ENOSYS` for every syscall-229 case. The pin returned
`1,000,000 ns` for all common clocks, `1 ns` for process/thread CPU clocks,
`0` for a null output pointer, and the expected invalid/negative errors.

## Implementation

- `rust/kernel/syscall/src/lib.rs` adds syscall 229, signed clock narrowing,
  and dispatch through the same clock lookup precheck as `clock_gettime`.
- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` derives the low resolution
  from `clocksource::tick_nsec(CONFIG_HZ)`, returns `1 ns` for SCHED CPU
  clocks, validates negative CPU targets, checks alarm RTC state, and evaluates
  the callback before accepting a null output pointer. Non-null results use a
  shared checked 16-byte user-copy helper also used by `clock_gettime`.
- No CPU-time sample is needed for `clock_getres`; this does not implement the
  separate CPU-time sleep/gettime producers.

## Completed checks

From `rust/`, with `CARGO_BUILD_JOBS=24`:

- Focused syscall, timekeeping, and task tests: **115 passed, 0 failed** across
  20 targets (`focused.log`).
- Staged debug workspace `workspace.log.gz`: **2,690 passed, 0 failed, 0
  ignored** across 426 targets. Full release workspace job `ff74f7285c5e`
  also passed **2,690/0** (`workspace-release.log` and receipt).
- `cargo fmt --check` and `cargo clippy --all-targets` pass for
  `kernel-syscall`, `timekeeping`, and `task` (`fmt.log`, `clippy.log`).
- Payload build job `b2c7a53e1044` and verify job `e6c0c311e552` exited 0.
  Image `dist/ferrinux-mb1-x86_64.bin` SHA256 is
  `4ebd8b2b28ad8e7cc9283a8557d873a2320bdf5d501d1ab5d87df478dd80da02`;
  see `build.log`, `verify.log`, and
  `dist/build-record-clock-getres-20270101.json`.
- Matched Rust probe job `4d39c476bb95` exited 0. `differential.txt` records
  an exact match for every probed resolution, null-output result, high-bit
  narrowing, and negative-target error. No OPEN fields remain in this probe.
- Payload host Clippy and fmt were compared with a clean committed-base
  archive. Both stop at the same host no-std panic-unwind error and emit the
  same three payload warnings; payload fmt has the same five pre-existing
  hunks. The payload build also retains the same eight pre-existing warnings
  as the prior images. These are limitations, not new-pass claims
  (`clippy-payload.log`, `clippy-baseline.log`, `fmt-payload.log`, and
  `fmt-payload-baseline.log`).
- `python3 tools/tests/dependencies.py dispatch` and
  `python3 tools/tests/dependencies.py --reopen dispatch` left the affected
  row `recheck` with no register diff.

## Completed matrix and remaining gaps

- The initial matrix job `2899ce6066fa` was interrupted after a suspected
  SeaBIOS-only boot hang and recorded as failed; its raw output and diagnostic
  are preserved in `matrix-attempt1/` and `matrix-interrupted.txt`.
- Clean control job `b2c3ef54737b` reached the model. Fresh matrix job
  `c357f2f3e15e` then passed **20/20 checks**, with all eight boots on attempt
  1 and every comparison `DIFF-PASS` (`matrix-retry1/` and receipt).
- Process-CPU, thread-CPU, and valid negative CPU-clock sleep/gettime requests
  still need real task CPU-time and scheduler producers and remain `-ENOSYS`.
  The reference `PROCESS_1MS` timeout and the other open clock differentials
  remain unresolved.
- Dynamic POSIX clock descriptors, full alarmtimer suspend/RTC wakeup,
  signal interruption/remainder handling, time namespaces, and general
  scheduler/SMP behavior are not implemented or claimed.
