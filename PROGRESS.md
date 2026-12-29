# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Committed AP/RCU startup, per-CPU queues, inline migration, and payload/QEMU
units remain recorded under `docs/evidence/smp-locking/`. The linked
slab-continuation and kernel `rcu_barrier_entrain` candidate passes focused
SLUB 27, complete SLUB 352 in both profiles, complete RCU 50 in both profiles,
and staged workspace 2,079. Evidence:
`docs/evidence/smp-locking/offline-linked-migration-20261229/`. Payload
`xtask verify` and QEMU pass 20/20 on first-attempt boots; image SHA-256
`ceb26a1d42c47192754faa603024bcbd9ddb0b61e2ed5da1473395c19ade9d2c`.

The full 149-test SLUB SMP Miri group remains unlaunched: latest available
memory was 13,077 MiB versus the 13,312 MiB admission threshold. Failed or
interrupted Miri jobs `6eec72a6b67e`, `635d62f1f0a8`, `5d70c8320fbd`, and
pool job `6bd1d73721a5` remain unverified; fresh pool Miri is open.

The full blocking kernel `rcu_barrier` driver, dead-CPU transition, live
SMP/IRQ/hotplug, registry/pool, general RCU concurrency, and other rewrite
obligations remain open. Keep `workers`, `offline`, and `flush` in recheck.
Registry still needs dynamic storage and descriptor/per-cache creation rollback.

Blocked workers on smp <general RCU concurrency, full node-tree/workqueue init,
real scheduler/IRQ/migration/hotplug, non-pair readers, and Miri>. Next: run the
full SLUB SMP Miri group when memory permits, then continue registry/pool and
live hotplug work. See `docs/design/offline-linked-migration.md` for this unit's
remaining bounded-model limits.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/mm/slub/src/rcu.rs:1091-1160 rust/mm/slub/tests/rcu_tests.rs:1223-1260
```

Jobs: docs/engineering/job-delivery.md.
