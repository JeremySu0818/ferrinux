# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Continue on main. RCU barrier and SLUB callback queues remain separate. Scoped
CPU-unwind, deferred-queue, CPUHP and offline-owner repairs pass focused tests;
latest verified workspace 2173, SLUB 395+395, tooling 40. Hotplug+STA image
`7d454300…` and matrix `389b717ee37a` passed 20/20. Evidence:
`docs/evidence/smp-locking/hotplug-sta-opaque-pkg-20261230/`.

Insertion re-add aborts in QEMU; fresh-slot add passes. The disabled-LAPIC
repair now boots and removes `SMP=3,maxcpus=4` with three present CPUs; the
four-CPU control also passes. Its workspace exercise passed 2173 tests and its
QEMU matrix passed 20/20 (`3daec03158e0`). Online-capable possible-but-not-present topology and
permanent live RCU production remain open. A disposable XArray probe proved
two real `xa_node_free` callbacks migrate unchanged from CPU 1 to CPU 0 during
QMP removal, but its probe-only changes are not production evidence; see
`docs/evidence/smp-locking/hotplug-xarray-probe-20261230/` and
`docs/evidence/smp-locking/topology-disabled-lapic-20261230/`.
General AML, insertion/online transitions, scheduler/IRQ interleaving,
`maxcpus>4`, and W+X parity also remain open.

Blocked workers on smp <RCU/node-tree/workqueue, scheduler/IRQ/migration,
non-pair readers>. Next: finish topology verification and a permanent real RCU
producer through a live production caller; registry/descriptor lifetime
separate. Keep stale handles/VMA/partial release open.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Context maintenance isolation and page refresh passed 40 tooling tests.
Jobs: docs/engineering/job-delivery.md.
