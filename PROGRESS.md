# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**; the node-refill
fallback and stale-pair regression are landed.

SMP adds caller/GP split, per-task CPU projection, preflight/migration guard,
serialized direct-AP RCU initialization, and boot-time waiting for runtime
GP/per-CPU guards. Boot-guard affected suites pass 388/profile; the pool
inuse repair adds one SLUB regression (333/profile). Debug/release workspaces
pass 2,046 tests in 356 clean blocks each. Prior xtask, 20/20 QEMU, and
four-corpus oracle evidence remains. Evidence:
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/smp-caller-gp-20261229/`
and `docs/evidence/smp-locking/rcu-slab-overflow-20261228/smp-boot-rcu-init-20261229/`.
General RCU concurrency, full initialization, real scheduler/IRQ/migration/
hotplug, and Miri remain open.

`ctor` is closed by the formal differential at revision
`b7c74cc5403e4d86b278b5d98ccdd9eed9ee647a`
(`docs/evidence/ctor-scratch/verify-ctor-closure-20261229.log`). Registry remains
recheck: the 80-cache production probe hits the 64-entry cap; see
`docs/design/registry-dynamic-storage.md`. Allocator/VMA recovery, public-bulk,
and Maple Tree remain open.
Earlier allocator/VMA evidence: `docs/evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/`
and `docs/evidence/directional-munmap-20261228/`. Regular payload/QEMU meta
conditions remain skipped. Full SLUB SMP Miri remains admission-blocked
(13,312 MiB default vs 8,947 available); focused RCU and four SLUB SMP targets
passed 1/1 and 9/9 with one worker (2,048/4,096 MiB budget). Live
page-table/`VM_ACCOUNT` verification remains open.
Handoff: `python3 tools/tests/local_paths.py handoff`.

Earlier Miri/CAS evidence: `docs/evidence/smp-locking/rcu-slab-overflow-20261228/shared-lock-20261228/`.
Refcount/DONTUNMAP 2,038; reader 2,039+oracle; latest SMP 2,044+oracle; QEMU 11.1.4.

Blocked workers on smp <general RCU concurrency, full node-tree/workqueue
initialization, real scheduler/IRQ/migration/hotplug, non-pair readers, and Miri>
Full refill fallback, non-pair reads, and live scheduler/IRQ remain open.
Keep `workers`, `offline` and `flush` in recheck. Live workqueue, vmalloc,
CPU-hotplug producers and full rollback remain open.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/smpboot.c:268-303 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:15238-15295 rust/kernel/rcu/tests/boot_concurrency.rs:6-76
```

Jobs: docs/engineering/job-delivery.md.
