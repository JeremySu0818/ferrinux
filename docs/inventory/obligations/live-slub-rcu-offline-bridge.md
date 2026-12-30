# SLUB offline RCU callback bridge

Status: partially addressed; the active `smp` obligation remains **recheck**.

The offline owner now performs two explicit migration legs: the existing GP
machine callback-list migration and the SLUB per-CPU deferred-reclamation queue
migration.  The second leg allocates a fresh barrier ID and commits the shared
`migrated` state only after both succeed, skipping re-migration once
`callbacks_migrated` is set so retries cannot duplicate callbacks.  The
destination IRQ guard now holds `&mut SlubState` safely without raw pointers.
Cross-CPU SLUB RCU callback migration translates stamps into the destination's
`completed_gp` coordinate space (preserving pending grace-period waiting and
avoiding spurious barrier stalls when the source had a higher GP generation).
`CpuHotplugState::remove_cpu` preserves an unfinished transition for another CPU
on rejection, and `CPU_FLAGS_OFFSET_RW` clears combined event bits independently.

The final image is `f44c15b0…`.  The staged workspace passes 2,328 tests, the
focused offline-owner suite passes 15 tests including real queued-slab migration,
destination GP stamp translation, and failure/retry, and the latest review
evidence is under `docs/evidence/smp-locking/review-85-20261230/README.md`.

Evidence: `docs/evidence/smp-locking/rcu-offline-bridge-20261230/README.md`, with
raw matrix, differential, build, and lint records in the same directory.

Still open: complete RCU grace-period and callback-lifetime verification across
SMP/IRQ interleavings, production netlink uevent/MODALIAS, full online/IRQ
handoff, the unsafe type-2 raw-NULL upstream mismatch, uncontrolled early-boot
timing, and the other MPS/MADT/SMP gates.  This unit does not claim complete
RCU, SMP, hot-add, non-Q35, or type-2 parity.
