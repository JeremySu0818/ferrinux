# Signal-mask syscalls — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`09d54bf40468f3cbabb62f4f8d67a7235007c0e9`. This is a bounded
`rt_sigprocmask`/`rt_sigpending` unit, not general signal delivery, a signal
producer, scheduler, SMP, or Ferrinux completion claim.

## Contract and counterexamples

Pinned `kernel/signal.c:3394-3478` requires an 8-byte native `sigset_t` for
`rt_sigprocmask`, snapshots the old blocked mask before importing `nset`,
removes SIGKILL/SIGSTOP from the imported set, and writes the old mask only
after a successful mask transition. A null `nset` does not validate `how`.
A valid transition remains committed if the old-mask output copy faults.
`rt_sigpending` accepts lengths 0 through 8, returns blocked pending bits in
native little-endian order, and rejects larger lengths before copying.

The pre-change Rust image returned `-ENOSYS` for both syscalls. The matched
probe distinguishes null-`nset` invalid-`how`, input/output faults, unblockable
bits, short and zero-length copies, and the post-change output-fault case.

## Implementation

- `rust/kernel/task/src/signal.rs` owns `SIG_BLOCK`, `SIG_UNBLOCK`, and
  `SIG_SETMASK` transitions, unblockable-bit handling, and blocked-pending
  composition over the existing private pending queue.
- `rust/kernel/task/src/lib.rs` exposes the current task's real mask snapshot
  and transition to the syscall boundary.
- `rust/kernel/syscall/src/lib.rs` adds syscalls 14 and 127, native size checks,
  old-mask snapshot/copy ordering, and default `ENOSYS` sink boundaries.
- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` supplies checked user input
  and output copies, including safe zero-length copy handling.
- `rust/kernel/task/tests/signal.rs` and
  `rust/kernel/syscall/tests/signal_masks.rs` cover state transitions and
  copy-failure effects.

## Matched differential

The identical initramfs
`f879ad03ca4ea6396683f41dce0a660d352e992e5319d5c5c358207fcf3a9e4b`
ran to orderly shutdown on the reference and Rust image
`89dbdfea1df51f20eb1530f83991d978bf2b18544cc96d5241dade0f86184f62`.
**39/41 fields match exactly.** Every `rt_sigprocmask` and `rt_sigpending`
return-code and output field matches, including all error-order and short-copy
cases. The two remaining fields are the explicitly open `kill` producer gap:
`KILL_USR1_RC` is `-38` versus `0`, and `PEND_AFTER_KILL_OUT` is `0` versus
`512` (blocked SIGUSR1). `PEND_AFTER_KILL_RC` itself matches. Raw logs and the
field-level record are in `reference.log`, `rust.log`, and `differential.txt`;
pre-change logs are preserved as `before-reference.log` and `before-rust.log`;
the earlier pre-format pair is retained as `pre-format-reference.log` and
`pre-format-rust.log`.

## Completed verification

- Final build job `6c518fedefbb` exited 0 and produced image `89dbdfea…`;
  `verify-final.log` also exited 0 on that immutable image.
- The fresh staged debug exercise `workspace-final.log.gz` passed **2,707/0**
  across 430 result rows, with `Exit 0` and the final staged-input snapshot.
- Final focused task/syscall tests passed 12/12 and 6/6. Touched-crate Clippy
  and rustfmt pass; payload Clippy retains the same no-std error and three
  warnings as the clean baseline, and payload fmt retains only the same five
  pre-existing hunks.
- Final release job `ffc89728c2d9` exited 0 with **2,707/0** across 430 result
  rows (`workspace-release-final.log` and `.gz`).
- The first final Q35 attempt failed 14/20 because three small-memory flag
  logs were intermittently truncated; matched controls and all 12 affected
  comparison retries passed on the same image. The failed matrix and retry
  evidence are preserved in `matrix-final-failed/` and `retry-*/`.
- Fresh full Q35 job `6f7348bf2c46` passed **20/20** on image `89dbdfea…`;
  all eight boots reached the model on attempt 1 and every comparison is
  `DIFF-PASS` (`matrix-final2.log` and `matrix-final2/`).

## Remaining gaps

Shared/process pending queues and normal user signal producers (`kill`,
`tgkill`, and related interfaces) are not implemented. Signal delivery,
handlers, restart, multi-thread/process-group behavior, general scheduler, and
SMP remain open. The existing checked-copy model does not claim arbitrary
partial user-copy fault recovery. These bounded results do not claim full
signal or Ferrinux acceptance.
