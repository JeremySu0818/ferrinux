# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Integrated the 37 local scratch increments through `16d7854e` plus pending
pipe and memfd evidence into this checkout. Continue here on main. The
temporary export is superseded. See `docs/evidence/main-integration-20261230/`.
Registry rollback, slab zeroing, pool preflight, O_PATH and descriptor
creation repairs are bounded. The RCU barrier model is serialized. Kernel
and SLUB callback queues remain separate. Historical jobs are retired.
Prior integration verified 2,141 workspace tests, 874 release tests across six
crates, 36 tool tests and 20 QEMU comparisons. All eight boots reached the
model on attempt one. The four skipped conditions were replayed with original
metadata. A fresh matrix passes 20/20 with metadata required. All six crates
pass formatting. See `docs/evidence/boot-conditions-20261230/`.

The scoped CPU-unwind guard restores unlocked callbacks and records blocked
restores. Pre/post probes: 101/`current_cpu=1` -> 0/`current_cpu=0`.
Workspace 2,143 and SLUB 381 debug/release pass; payload build/verify and QEMU
20/20 pass (reg256 retry was the documented PIT flake). The blocked recovery
regression also passes; production payload is unchanged from `ffdbf4d0`. See
`docs/evidence/smp-locking/cpu-migration-unwind-20261230/`.

Blocked workers on smp <general RCU concurrency, full node-tree/workqueue init,
real scheduler/IRQ/migration/hotplug and non-pair readers>. Next: continue smp
with live IRQ/lock-ordering and migration/hotplug execution; registry growth
and descriptor lifetime through pool teardown remain separate. Keep stale
handles, VMA recovery and partial release paths open.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Context maintenance isolation and page refresh passed 40 tooling tests.
Jobs: docs/engineering/job-delivery.md.
