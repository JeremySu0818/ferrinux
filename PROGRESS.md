# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** remains the registered prerequisite of `workers` and stays
**recheck**. Against `a60767b`, object retries preserve the next batch's IRQ.
RCU sheaves detach as a whole after objects and retain their order on failure.
The new `smp_sheaf_retry` target checks overflow during a detached retry.
Four differential suites and Clippy passed. The verified
`smp-queue-20261228a` payload passed QEMU 20/20 on first attempts.
This verification round is finished. Workspace passed 1,875 and harness
tests 39. Six completed Miri targets passed 82/82. No rerun scheduled.
See `docs/evidence/smp-locking/README.md` for evidence and limits.

The previous atomic IRQ Miri run lost its shell. Historical discard and
buddy corpus timeouts are incomplete. See the earlier evidence records.

Next audit: split per-CPU sheaf/CPU ownership from shared node-list and
buddy-model ownership for `__slab_free`, optimistic return, and partial
allocation (see `docs/evidence/smp-locking/scheduler-ownership-next.md`).
Try two CPUs allocating and freeing in one cache with independent sheaves
and a node-partial update. Check object identities, partial links and failure
ownership. Use the QEMU 11.1.4 path in verification.md for the pinned matrix.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, non-pair record
readers, live sheaf scheduler callers, and CPU-hotplug execution>

Partial bulk holds the node lock. Shared deferred work has a serialized
owner. Free and optimistic return still require exclusive state and buddy
access. Audit non-pair record reads during the ownership split. Keep
`smp` open until real scheduler and IRQ execution is verified.

Keep `workers`, `offline` and `flush` in recheck. Live system workqueue,
vmalloc and CPU-hotplug producers and full rollback remain open.

```sh
python3 tools/tests/context.py smp mm/slub.c:5801-5905 rust/mm/slub/src/sheaf.rs:1571-1690 rust/mm/slub/tests/free_tests.rs:1527-1598
```

Keep future work local unless separately authorized.
