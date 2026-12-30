# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Continue on main. RCU barrier and SLUB callback queues remain separate. The
bounded event-1 hot-add device-check repair passes workspace job `846f25b9597c`
(2175 tests, 0 failed/ignored), release affected crates (265 tests), and matrix
job `ad8666fbff91` (20/20, all boots attempt 1). Image `b57d2ab8…` is verified;
fresh-slot reference/Rust both emit `_OST` source 1/status 0 and the LAPIC
diagnostic, while possible/present/online masks remain `0x7`. Normal removal
still emits 132 then 0. Evidence:
`docs/evidence/smp-locking/hotadd-device-check-20261230/`.

A successful topology lookup remains the explicit `HotaddUnsupported` boundary:
hot-add registration/_PDC/driver binding and online transition are not claimed.
Insertion re-add aborts inside QEMU in both disposable controls before a
`device_add` response. Permanent live RCU production, online-capable
possible-but-not-present topology, general AML, scheduler/IRQ interleaving,
`maxcpus>4`, and W+X parity remain open. The earlier disposable XArray probe
proved two real `xa_node_free` callbacks migrate from CPU 1 to CPU 0, but is not
production evidence; see `docs/evidence/smp-locking/hotplug-xarray-probe-20261230/`.

Blocked workers on smp <RCU/node-tree/workqueue, scheduler/IRQ/migration,
non-pair readers>. Next: complete the final evidence review and local commit,
then integrate a permanent real RCU producer through a live production caller;
registry/descriptor lifetime separate. Keep stale handles/VMA/partial release
open.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Context maintenance isolation and page refresh passed 40 tooling tests.
Jobs: docs/engineering/job-delivery.md.
