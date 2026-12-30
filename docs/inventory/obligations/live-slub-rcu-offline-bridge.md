# SLUB offline RCU callback bridge

Status: partially addressed; the active `smp` obligation remains **recheck**.

The offline owner now performs two explicit migration legs: the existing GP
machine callback-list migration and the SLUB per-CPU deferred-reclamation queue
migration.  The second leg allocates a fresh barrier ID and commits the shared
`migrated` state only after both succeed.  A failed SLUB preflight leaves the
transition retryable and records `last_error`; it does not discard or duplicate
the queued slab or sheaf.  The destination IRQ guard remains alive across both
legs with a documented stable-cell/disjoint-field invariant.

The final image is `21ac9765…`.  The staged workspace passes 2,270 tests, the
focused offline-owner suite passes 12 tests including real queued-slab migration
and failure/retry, and the final Q35 matrix job `4a0ac5e7ab6d` passes 20/20
DIFF-PASS.  Running remove/reinsert masks and messages match the pinned reference.

Evidence: `docs/evidence/smp-locking/rcu-offline-bridge-20261230/README.md`, with
raw matrix, differential, build, and lint records in the same directory.

Still open: complete RCU grace-period and callback-lifetime verification across
SMP/IRQ interleavings, production netlink uevent/MODALIAS, full online/IRQ
handoff, the unsafe type-2 raw-NULL upstream mismatch, uncontrolled early-boot
timing, and the other MPS/MADT/SMP gates.  This unit does not claim complete
RCU, SMP, hot-add, non-Q35, or type-2 parity.
