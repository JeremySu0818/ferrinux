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

The scoped CPU-unwind guard, deferred-queue claims, CPUHP transition guards,
and production RCU offline owner preserve reader and callback ownership. The
ordering/retry repair and partial idle-dead validation pass eight focused
owner tests; the fresh workspace exercise passes 2,155 tests, SLUB debug/release
pass 393 each, and 40 tooling tests pass. Payload build/verify passed. Matrix
job `d3e235c96beb` passed 20/20 but is stale after a comment-only Rust
correction; final workspace refresh passed 2,155 tests and final payload
build/verify passed. Final QEMU matrix job `a7d1d4f73907` passed 20/20 after
an independent full-log audit. See
`docs/evidence/smp-locking/rcu-offline-partial-state-20261230/`,
`docs/evidence/smp-locking/rcu-offline-ordering-20261230/`, and
`docs/evidence/smp-locking/cpuhp-unwind-20261230/`.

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
