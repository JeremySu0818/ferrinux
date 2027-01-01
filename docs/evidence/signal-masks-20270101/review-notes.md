# Adversarial review notes

Scope: staged changes in `rust/kernel/task/src/{signal.rs,lib.rs}`,
`rust/kernel/task/tests/signal.rs`, `rust/kernel/syscall/src/lib.rs`,
`rust/kernel/syscall/tests/signal_masks.rs`, and the x86-64 payload's syscall
sink/copy closure. The active SMP/NPROC obligations are unchanged.

## Upstream branches and owners

- `rt_sigprocmask` size check precedes all state and user access. The old mask
  is sampled before `nset` import. A null `nset` bypasses `how` validation; a
  non-null `nset` is copied before `how` is applied. SIGKILL/SIGSTOP are removed
  from the imported set. The state commit precedes the optional old-mask output.
- `rt_sigpending` rejects sizes above eight before sampling, then returns the
  pending-and-blocked mask using the requested native prefix length. A zero
  length still crosses the checked user-output boundary without performing a
  null/zero-length raw copy.
- `SignalState` owns the blocked set and private pending queue. The payload
  borrow ends before each user copy. No shared/process pending producer or
  normal signal-delivery claim is made.

## Distinguishing cases

1. `how=99`, `nset=NULL`, valid `oset`: Linux returns 0 and the old mask;
   validating `how` unconditionally would be wrong.
2. Valid `SIG_SETMASK` with faulty `oset`: Linux returns `-EFAULT` but retains
   the new mask; rolling it back would be wrong.
3. Faulty `nset` plus valid `oset`: Linux returns `-EFAULT` before either the
   transition or old-mask output.
4. Pending lengths 0, 1, 7, 8, and 9: only the requested prefix is written;
   length 9 fails before output. Null and low invalid pointers succeed at zero
   length, while nonzero copies fault.
5. Imported SIGKILL/SIGSTOP bits: they must not appear in the resulting mask;
   high signal bit 64 must survive.

## Failure and concurrency review

Input faults have no visible state effect. Invalid `how` has no output or state
effect. Output faults occur after the commit and deliberately do not roll it
back. Task guards are released before user copies. The implementation is for
the stopped single init task; it does not claim SMP locking, shared pending
queues, signal restart, or delivery after unblocking. The checked-copy model
also leaves arbitrary partial-copy fault recovery open.

## Evidence boundary

The pre-format matched probe matched every target-mask/pending field. The two
remaining fields are the separate unimplemented `kill` producer and its pending
result. Final rustfmt/error-mapping cleanup requires a fresh image, matched
probe, workspace runs, and Q35 matrix; earlier results are retained but are not
final coverage. An intermediate `--review` after the cleanup was rejected with
`Tested inputs changed. Repeat --exercise with a fresh log`; it is not a pass.
The fresh `workspace-final.log.gz` exercise then passed 2707/0 with `Exit 0`;
the final release job also passed 2707/0. The final review uses that fresh
exercise log and the final staged snapshot. The first final Q35 attempt failed
14/20 on three intermittently truncated flag logs; matched controls and all 12
affected comparison retries passed on the unchanged image. The failed attempt
and retries are preserved. Fresh full matrix job `6f7348bf2c46` then passed
20/20 on the unchanged image, with every boot on attempt 1 and every comparison
`DIFF-PASS`.
