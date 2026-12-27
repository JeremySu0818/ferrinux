# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. At `e2472cc9`,
TYPESAFE slabs extend the FIFO at capacity during free and shrink.
Workspace 1,882, SLUB 270 per profile, four oracles, Clippy and QEMU 20/20
passed. Both overflow differentials and negative controls reproduced.
See `docs/evidence/smp-locking/rcu-slab-overflow-20261228/README.md`.

Legacy Miri `413660b342f8` failed after free_tests 20/20; RCU/shrink remain
unverified. Partial evidence is saved and the job acknowledged. Commit
`fec05b2c` landed slow-free and `406d3e71` landed optimistic return with
sealed state, node/model guards, and stale-CAS/TAIL regressions. Workspace
1,884 and SLUB 272 per profile passed. Miri `17df357afa65` is preliminary
(snapshot mismatch; currently in the known long `lp2_order_boundary` case);
final-snapshot Miri `e0c90ff111e5` passed 43/43 and `c7c3fa0a238d` plus the
repository harness passed 41 tests. New long jobs use `jobs.py start`.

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
python3 tools/tests/context.py smp mm/slub.c:5764-5791 rust/mm/slub/src/sheaf.rs:1745-1864 rust/mm/slub/tests/sheaf_tests.rs:1487-1508
```

Keep future work local unless separately authorized.
