# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Latest SMP recovery adds caller/GP split, per-task CPU projection, preflight,
and active-migration guard. BSP early RCU initialization is followed by an
AP alive-release handshake: the BSP initializes each RCU slot before TSC
sync and before F21_ONLINE publication, without AP-global access. Affected
suites pass 386/profile; debug/release workspaces pass 2,043 tests in 355
clean blocks; xtask build and the 20/20 QEMU matrix pass (regular meta
skipped). Four-corpus oracle passes x8. Evidence:
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/smp-caller-gp-20261229/`
and `docs/evidence/smp-locking/rcu-slab-overflow-20261228/smp-boot-rcu-init-20261229/`.
`smp` stays recheck for direct AP-side RCU execution, full RCU initialization,
real scheduler/IRQ/migration/hotplug, and Miri.

Prior allocator/VMA evidence remains under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/`
and `docs/evidence/directional-munmap-20261228/`. Allocator/VMA recovery,
ctor/registry, public-bulk, and Maple Tree remain open; the payload/QEMU
matrix passed with regular meta skips. Miri remains admission-blocked (last
recorded 7,985 MiB available vs 13,312 required); affected Miri and live
page-table/`VM_ACCOUNT` verification remain open. Handoff:
`python3 tools/tests/local_paths.py handoff`.

The earlier `0be734f1ad96` Miri failure and CAS rwlock repair are recorded under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/shared-lock-20261228/`.
Refcount/DONTUNMAP 2,038; reader final 2,039+oracle-pass; latest SMP candidate
2,043+oracle-pass; ctor recheck; public-bulk, prefill/Maple Tree, and SMP/IRQ/hotplug
remain open; `smp` recheck (AP-side/full-boot blockers), QEMU 11.1.4.

Blocked workers on smp <AP-side RCU execution, full RCU node-tree/workqueue
initialization, real scheduler/IRQ/migration/hotplug, non-pair record readers,
and Miri>

Full refill fallback, non-pair reads, and live scheduler/IRQ remain open;
`smp` stays recheck until real execution is verified.

Keep `workers`, `offline` and `flush` in recheck. Live system workqueue,
vmalloc and CPU-hotplug producers and full rollback remain open.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4411-4456 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:16041-16120 rust/kernel/task/tests/reader_cpu_context.rs:138-177
```

Jobs: docs/engineering/job-delivery.md.
