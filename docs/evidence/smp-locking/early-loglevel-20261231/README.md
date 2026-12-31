# Early loglevel producer — 2026-12-31

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Implementation

`rust/kernel/printk/src/early.rs` implements the pinned early `quiet`, `debug`,
`loglevel`, and `ignore_loglevel` state transitions, including C base-0 numeric
prefixes and signed wraparound.  `LogConsoleCfg` now carries a signed loglevel,
and the payload's console flush uses the live configuration instead of a fresh
default.  An early prescan establishes state before the first record;
`f15_parse_early_options` replays tokens at the C diagnostic site without
resetting that state, preserving event order and final-state suppression.

The focused `early_loglevel` tests pass in debug and release (4 tests), and the
payload compiles and passes `xtask verify`.

## Builds and differentials

- Initial build job `f1c0004a696a` produced image
  `70223fe59213662535ba06c76028c2747d47fc99883f8cd2f31218d9d16fea1e`.
- Replay build job `c37755397fb4` produced image
  `91e07a19599732739be01242830a8f0b46f5c427a7a4ae48ec5464b970bb580a`.
  Both build records and raw logs are preserved; the replay image also passes
  `xtask verify`.
- `quiet`, `loglevel=4`, zero/negative and overflow suppression cases match the
  reference's init-only console outcome in the sequential recheck.  The
  `loglevel=7` and `loglevel=255` controls retain normal output, and option-order
  controls distinguish `quiet loglevel=7` from `loglevel=7 quiet`.
- `loglevel=abc` emits the pinned malformed-option diagnostic at the early
  site.  `ignore_loglevel` emits `printk: debug: ignoring loglevel setting.`
  at that site and overrides suppression.  These are state/diagnostic checks,
  not claims that all debug-level records are implemented.
- `loglevel=6` remains **DIFF-FAIL**: the reference retains notice-level
  records while the candidate's existing info-level producers are suppressed.
  Full per-message severity and debug-record parity remain open.
- A few reference runs contain an intermittent standalone `.` after the ROM
  escape sequence (`after-replay/` and `repeat/`).  Sequential rechecks in
  `recheck/` resolve the `loglevel=0`, malformed-quiet, and `08` cases; the
  `quiet-acpi` difference is retained as an inconclusive reference artifact,
  not silently normalized or counted as a candidate fix.

## Pending and open gates

Workspace job `3db8d262292b` failed in the unrelated `net-core` race test
`concurrent_callers_cannot_overrun_the_burst` (`left: 4`, `right: 10`).  The
raw log is preserved as `workspace-failed.log.gz`; six focused reruns passed.
Fresh workspace job `1c08538c6663` passed **2,554 tests** with zero failed and
zero ignored across 415 result groups; its original log, receipt, and exact
staged-input snapshot are preserved.  Q35 matrix job `aabb1f3df00e` passed
**20/20 DIFF-PASS** with all boots on attempt 1 and no retries.  Initial
exec-stack argv/envp, allocation-failure injection, overflow termination
parity, NPROC geometry, and the other recorded VFS/PM/registry/SMP gates remain
open.
