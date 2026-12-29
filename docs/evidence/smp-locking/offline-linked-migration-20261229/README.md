# Linked offline migration and kernel barrier verification — 2026-12-29

Base HEAD: `b440b58ec0876f5cc7136e5040b19fcd9f90841e`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

## Discriminating result

`before.log.gz` retains the pre-fix regression: a full CPU1 inline queue plus a
real deferred slab fails offline migration with `RcuMigrationLinked`.  The
fixed regressions cover linked-chain retention, exact done/pending order,
real callback draining, duplicate-slab rejection, atomic multi-source failure,
and retry.  `focused-final.log.gz` records **27/27** focused SLUB RCU tests.

## Host suites

- `slub-debug.log.gz` and `slub-release.log.gz`: **352 passed** in each profile.
- `rcu-debug.log.gz` and `rcu-release.log.gz`: **50 passed** in each profile.
- `workspace-debug.log.gz`: **2,079 passed**, no failed or ignored tests.  The
  four warnings are pre-existing in `drivers-i2c` and `memblock`.
- `clippy-slub.log.gz` and `clippy-rcu.log.gz`: no warnings or errors.
- Formatting check passes for `slub` and `rcu`.

The kernel barrier target `barrier_tests.rs` covers empty entrainment,
sequence guards, FIFO callback invocation, count/completion transitions,
early exit, and a subsequent barrier.  The complete RCU suite includes it.

## Attempts and limits

Earlier compile/focused/negative logs are retained as attempt evidence; only
the final logs above are used for the counts.  The full 149-test SLUB SMP Miri
group was not launched: the latest observed memory was **13,077 MiB available**,
below the **13,312 MiB** admission threshold.  No focused or full Miri result is
claimed for this candidate.

The implementation does not close the full blocking kernel `rcu_barrier`
driver, dead-CPU transition, live SMP/IRQ/hotplug, registry/pool, or other
rewrite obligations.  Sheaf callbacks retain the existing inline ownership
rule; an order requiring a sheaf beyond that bound fails with
`RcuQueueOverflow` rather than being reordered or dropped.

Payload and QEMU results are in
`docs/evidence/smp-locking/qemu-offline-linked-migration-20261229/`.
