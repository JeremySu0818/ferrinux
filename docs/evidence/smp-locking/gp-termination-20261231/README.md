# User GP termination work

This directory retains the original set-ID reproduction and the bounded
per-task signal/group-exit state unit. It does **not** claim runtime GP or
signal-delivery parity.

## Reproduction

`repro-head3227/` contains the failed job record, both raw Q35 boots, metadata,
runner logs, and verified input hashes for job `6f558ee4b16b`. The reference
reaches a general-protection fault and the global-init panic with exit code
`0x0000000b`; the candidate reaches `AUX_NULL` and times out. The job's exit 1
is the probe runner's expected rejection of that mismatch, not a passing test.

## Bounded state unit and current candidate

`rust/kernel/task/src/signal.rs` and `rust/kernel/task/tests/signal.rs` implement
and test the default-action state transitions: forced-signal pending state,
unblock/ignore reset, fatal delivery, `PF_SIGNALED`, group-exit code preservation,
and the syscall exit-code shift. Handler and stop deliveries are returned
explicitly rather than discarded. The new user-#GP entry consumes the default
SIGSEGV path; custom signal frames, job-control scheduling, core dumps, the full
register/call trace, CLI/STI fixup, and general VMA semantics remain open.

The earlier focused debug/release signal tests and complete `task` suite passed,
and workspace job `b468b4b2e5ef` passed **2,587 tests** with zero failed and zero
ignored across 419 result groups. That historical result does not close the
runtime GP gate.

## Current differential evidence

- `build-final-20270101/` records the `c2cf1deb…` build and image verification.
- `probe-final-20270101/` records the exact set-ID differential: the trap
  prefix, IP, VMA suffix, panic text/exit code, and orderly exit match, but the
  initial-stack SP and full register/call-trace records still differ.
- `matrix-final-20270101/` records the final **20/20** Q35 matrix with all boots
  on attempt 1. `matrix-final-failed-20270101/` and `matrix-final-repro-20270101/`
  preserve the earlier truncated capture and its successful focused reproduction.
- `workspace-checked-20270101/` and `workspace-gp-final-20270101.log.gz` record
  **2,621 passed, 0 failed, 0 ignored** across 421 groups.
- `build-regs-20270101/`, `workspace-regs-20270101/`, and
  `probe-regs-20270101/` record the `9560c02c…` register-dump candidate:
  build/verify, **2,624 passed, 0 failed, 0 ignored**, and the exact differential.
  The probe remains **DIFF-FAIL** for SP/RBX/R14, missing CPU/hardware/call-trace
  records, and the other open termination gates; the auxv comparison also
  identifies the missing CRNG/VDSO producers behind the initial-stack geometry.
- `matrix-regs-20270101/` records the `9560c02c…` Q35 matrix: **20/20 checks**,
  with `reg256` on attempt 2 after one PIT retry and every other boot on attempt 1.
- `workspace-attempt-20270101/` preserves an invocation that selected an existing
  log path and ran no tests; it is not a passing result.
