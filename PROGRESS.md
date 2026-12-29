# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

The candidate at base `33a1efa1b04b486aeacd1fd8f5c5fecb06d4a124`
implements stable whole-`RcuData` cell/handle access without changing embedded
callback heads or layout contracts, serialized offline/dead-transition and
blocking `rcu_barrier` model operations, and descriptor insertion-failure
rollback. The SLUB queue model and kernel RCU callback-list model remain separate.

Verification on the candidate snapshot: official staged workspace **2094 passed**,
release affected crates **472 passed**, clippy clean, and focused Miri **43 passed**
plus layout **1 passed**. Combined SLUB evidence is **358/358** in debug and
release, focused RCU **32/32**, and init-chain **16/16**. The prior full
callback-list Miri target passed **12/12**; its layout assertions now have a
separate passing target. Evidence:
`docs/evidence/smp-locking/rcu-whole-access-20261230/`.

The full 149-test SLUB SMP Miri group remains unlaunched because available memory
was below the 13,312 MiB admission threshold. Original jobs `4da76cf27399`,
`21ce5e3556b4`, and `52890558d023` remain running and unverified here. Live
SMP/IRQ/hotplug integration, general RCU concurrency, dynamic registry storage,
and pool release/stale-handle work remain open. Payload/QEMU was not rerun for
this candidate.

Blocked workers on smp <general RCU concurrency, full node-tree/workqueue init,
real scheduler/IRQ/migration/hotplug, non-pair readers, and Miri>. Next: run the
full SLUB SMP Miri group when memory permits, then continue registry/pool and
live-hotplug work.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Jobs: docs/engineering/job-delivery.md.
