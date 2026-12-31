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

## Bounded state unit

`rust/kernel/task/src/signal.rs` and `rust/kernel/task/tests/signal.rs` implement
and test the default-action state transitions needed by a future real exception
caller: forced-signal pending state, unblock/ignore reset, fatal delivery,
`PF_SIGNALED`, group-exit code preservation, and the syscall exit-code shift.
Handler and stop deliveries are returned explicitly rather than discarded.
Custom signal frames, job-control scheduling, core dumps, and the hardware #GP
entry remain open.

Focused debug and release signal tests pass (5 tests each), as do the complete
`task` test suite, formatting, and Clippy. Workspace job `b468b4b2e5ef` passed
**2,587 tests** with zero failed and zero ignored across 419 result groups;
its original compressed log and exercise receipt are preserved here. No runtime
GP gate is claimed: the original GP/termination obligation remains open.
