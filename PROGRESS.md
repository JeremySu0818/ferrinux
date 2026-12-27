# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. At `e2472cc9`,
TYPESAFE slabs extend the FIFO at capacity during free and shrink.
Workspace 1,880, SLUB 268 per profile, four oracles, Clippy and QEMU 20/20
passed. Both overflow differentials and negative controls reproduced.
See `docs/evidence/smp-locking/rcu-slab-overflow-20261228/README.md`.

Legacy Miri `413660b342f8` failed after free_tests 20/20; RCU/shrink remain
unverified. Partial evidence is saved and the job acknowledged. Commit
`aaad2dab` landed fast-path allocation. The staged slow-free increment adds
node/model guards and a 116-line/3-free pinned-C differential plus a skip-free
control; serialized replacement remains open. Workspace 1,882 and SLUB 270 per
profile passed. Final-snapshot Miri `e0c90ff111e5` passed 43/43 with matching
inputs; final-snapshot Miri `c7c3fa0a238d` and the repository harness passed
41 tests. New long jobs use `jobs.py start`.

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
python3 tools/tests/context.py smp mm/slub.c:5801-5905 rust/mm/slub/src/sheaf.rs:1576-1695 rust/mm/slub/tests/free_tests.rs:1525-1595
```

Keep future work local unless separately authorized.
