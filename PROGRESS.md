# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Integrated the 37 scratch increments through `16d7854e`; continue on main.
The temporary export is superseded. Registry rollback, slab zeroing, pool
preflight, O_PATH, and descriptor creation repairs are bounded. RCU barrier
and SLUB callback queues remain separate. Prior integration evidence:
`docs/evidence/main-integration-20261230/` and
`docs/evidence/boot-conditions-20261230/` (2,141 workspace tests and 20/20
QEMU comparisons).

The scoped CPU-unwind guard, deferred-queue claims, CPUHP transition guards,
and production RCU offline owner preserve reader and callback ownership. The
ordering/retry repair and partial idle-dead validation pass eight focused
owner tests; the fresh workspace exercise passes 2,155 tests, SLUB debug/release
pass 393 each, and 40 tooling tests pass. Payload build/verify passed. Matrix
job `d3e235c96beb` passed 20/20 but is stale after a comment-only Rust
correction; final workspace refresh passed 2,155 tests and final payload
build/verify passed. Final QEMU matrix job `a7d1d4f73907` passed 20/20 after
an independent full-log audit. Interrupted migration and count-update recovery
now passes ten focused owner tests; the workspace exercise passes 2,157 tests,
SLUB debug/release pass 395 each, and 40 tooling tests pass. Payload
build/verify passed and recovery QEMU matrix job `b845845d90c0` passed 20/20
after an independent full-log audit. See
`docs/evidence/smp-locking/rcu-offline-recovery-20261230/`,
`docs/evidence/smp-locking/rcu-offline-partial-state-20261230/`,
`docs/evidence/smp-locking/rcu-offline-ordering-20261230/`, and
`docs/evidence/smp-locking/cpuhp-unwind-20261230/`.

Hotplug+STA: 2173 workspace; SLUB 395+395; tooling 40. Final image
`c448f5db…`; matrix `e9642adf15a2` 20/20 (PIT retry). Package `0xb`
and buffer repairs match. Evidence: `docs/evidence/smp-locking/hotplug-sta-package-20261230/`. Gaps open.

Blocked workers on smp <RCU concurrency, node-tree/workqueue init,
scheduler/IRQ/migration/hotplug and non-pair readers>. Next: live IRQ/lock
ordering and migration/hotplug; registry and descriptor lifetime remain
separate. Keep stale handles, VMA recovery and partial release open.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Context maintenance isolation and page refresh passed 40 tooling tests.
Jobs: docs/engineering/job-delivery.md.
