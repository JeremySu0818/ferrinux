# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Prior allocator gates and preflight receipts are under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/`.
VMA recovery now covers raw brk failures, guard gaps, per-record
mprotect, madvise and mlock changes, and best-effort mremap source cleanup.
Native mmap passes 119 per profile, fmt and Clippy pass, and the stock 35 C
comparisons plus three pinned move-cleanup comparisons match. See
`docs/evidence/directional-munmap-20261228/brk-protect/` and
`docs/evidence/directional-munmap-20261228/move-cleanup-20261229/`.
Debug and release workspaces each passed 2,027 tests (`4fa9435c306d`,
`96af06f30a4d`, and fresh debug exercise). Miri admission remains blocked at
7,765 MiB available vs 13,312 required. The operator stopped stale job `fb1867c92eb6` on different inputs.
Post-preflight failure injection, lock-clear rollback/dual-error ownership,
affected Miri, unmodeled merge attributes, anonymous fault lineage state,
and real page-table/`VM_ACCOUNT`/live move-path verification remain open.
No production global merge callers remain. Allocator/VMA recovery is not closed.
The ctor merge repair passes 331 SLUB tests per profile in the live tree;
combined debug job `2d185d3e5c25` and fresh exercise passed 2,028 tests.
Combined debug and 24-job release workspaces passed 2,028 tests (`2d185d3e5c25`, fresh exercise, `ade6bd37a355`). Handoff:
`python3 tools/tests/local_paths.py handoff`.

The earlier `0be734f1ad96` Miri failure and CAS rwlock repair are recorded under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/shared-lock-20261228/`.
Refcount/DONTUNMAP 2,038; reader final 2,039+oracle-pass; payload, QEMU,
public-bulk, prefill/Maple Tree, and real SMP/IRQ/hotplug remain open; `smp`
recheck (initialization blocker), QEMU 11.1.4.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, non-pair record
readers, live sheaf scheduler callers, and CPU-hotplug execution>

Full refill fallback, non-pair reads, and live scheduler/IRQ remain open;
`smp` stays recheck until real execution is verified.

Keep `workers`, `offline` and `flush` in recheck. Live system workqueue,
vmalloc and CPU-hotplug producers and full rollback remain open.

```sh
python3 tools/tests/context.py smp mm/slub.c:7361-7430 rust/mm/slub/src/sheaf.rs:1828-1910 rust/mm/slub/tests/smp_partial_collection.rs:433-536
```

Jobs: docs/engineering/job-delivery.md.
