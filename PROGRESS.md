# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**; node-refill
fallback and stale-pair regression are landed.

SMP adds caller/GP split, CPU projection, migration guards, serialized direct-AP
RCU initialization, and boot-time GP/per-CPU guard waits. Boot-guard suites pass
388/profile. The pool inuse repair adds one SLUB regression (333/profile); its
follow-up commits freelist head and inuse together with conflict/rollback handling.
Pair focused SLUB/VMA/file-table suites pass debug/release (333/308 per profile);
staged debug workspace passes 2,046 tests in 356 clean blocks. Earlier inuse-only
debug/release workspaces also pass. Prior xtask, 20/20 QEMU, and four-corpus
oracle evidence remains. Evidence:
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/smp-caller-gp-20261229/`
and `docs/evidence/smp-locking/rcu-slab-overflow-20261228/smp-boot-rcu-init-20261229/`.
General RCU concurrency, full initialization, real scheduler/IRQ/migration/hotplug,
and Miri remain open. Pair fresh full release workspace and pair Miri are pending.

Job `6bd1d73721a5` (pool Miri at `c3186f0a12`) is still running and predates
pair edits; it is historical, not pair verification or ACK. Logs:
`/tmp/opencode/miri-pool-inuse-job.log` and
`/tmp/opencode/miri-pool-inuse-20261229-c3186f0a/`.

`ctor` is closed by formal differential at `b7c74cc5403e4d86b278b5d98ccdd9eed9ee647a`
(`docs/evidence/ctor-scratch/verify-ctor-closure-20261229.log`). Registry remains
recheck: 80-cache probe hits the 64-entry cap; see `docs/design/registry-dynamic-storage.md`.
Registry review requires descriptor/per-cache creation rollback.
Allocator/VMA recovery, public-bulk, and Maple Tree remain open. Full SLUB SMP
Miri is admission-blocked (13,312 MiB default vs 8,947 available); focused RCU
and four SLUB SMP targets passed 1/1 and 9/9 with one worker (2,048/4,096 MiB).
Live page-table/`VM_ACCOUNT` verification remains open. Regular payload/QEMU
meta conditions remain skipped. Handoff: `python3 tools/tests/local_paths.py handoff`.

Blocked workers on smp <general RCU concurrency, full node-tree/workqueue init,
real scheduler/IRQ/migration/hotplug, non-pair readers, and Miri>. Full refill
fallback, non-pair reads, and live scheduler/IRQ remain open. Keep `workers`,
`offline` and `flush` in recheck. Live workqueue, vmalloc, CPU-hotplug producers
and full rollback remain open.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/smpboot.c:268-303 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:15238-15295 rust/kernel/rcu/tests/boot_concurrency.rs:6-76
```

Jobs: docs/engineering/job-delivery.md.
