# Review hold — accounting and boot evidence — 2027-01-01

## Boot capture

Job `be65d4bb0a97` exited 0 and reported 20/20 `DIFF-PASS`, but its raw
`reg-2048` stream contained only the early protocol records followed by the
init sentinel. The same-image diagnostic was complete. Earlier project evidence
records this as an intermittent serial-capture failure, not proof of a kernel
regression. The original matrix, receipt, metadata, input manifest, and control
are preserved in `matrix-lockfree-anomalous-reg2048/`; the old receipt was cleared
only after that preservation. No full-payload acceptance is claimed from it.
The subsequent job `7d2b139a4e7f` failed 19/20: `reg4096` timed out before any
kernel record and `reg2048` was truncated again. Its raw logs, reports, receipt,
and input manifest are in `matrix-lockfree-verify-failed/`; it is not a retry
or a passing result. A focused same-image `reg4096` control completed with a
full log and DIFF-PASS, retained beside that failed matrix.

## HPET endstate race

Job `39e0e02b551b` failed because `flag512` panicked at `main.rs:35134` and
timed out without the init sentinel. The paused diagnostic `2d48b8b62498`
reached the init sentinel and QEMU exit 99, with `RTC_RETURN fired=1 cfg=0x130`
after reinit. The failed endstate read the fired counter and T1 CFG separately,
allowing IRQ8 to run between them and create a false mismatch. The working-tree
revision takes both values in one IRQ-excluded snapshot and restores the prior
IF state before assertions. Four focused 512 MiB flag boots on image
`4e34b2d9…` complete without an HPET panic; the final Q35 matrix passed 20/20
with full raw boots. The matched NPROC probe remains DIFF-FAIL (reference 7881,
candidate 8028); see `nproc-hpet/`. Evidence is in `matrix-hpet-passed/`,
`matrix-acceptance-failed/`, `hpet-return-diagnostic/`, and `hpet-focused/`.

## Accounting review

The separate accounting objects fix the reproduced task-slot `Busy` failure and
the focused reentrant-tick regression passes. The working-tree revision also
replaces the draft's separate generation/fired writes with one atomic nanosleep
state word and direct stale-claim regressions for disarm and rearm; those two
unit tests pass. Debug and final release workspaces each pass 2716 tests; the
HPET-snapshot payload build verifies and its Q35 matrix passed 20/20.

The remaining bounds are explicit:

- `cpu_times_unlocked` is not claimed to be a linearizable multi-field snapshot.
  The pinned configuration has `CONFIG_VIRT_CPU_ACCOUNTING_GEN` disabled and
  `CONFIG_64BIT=y`, so raw user/system reads are consistent with that target;
  scheduler-runtime and SMP interleavings remain separate open work.
- Arm/disarm are serialized process-context transitions, with IRQs excluded in
  the live syscall caller. The tick path does not wait for them. This is not a
  claim of general concurrent-rearm or SMP safety.
- Real scheduler current-task migration and SMP/RCU callers remain open, as
  recorded in the main evidence README. The failed boot matrices are not
  payload acceptance evidence.
