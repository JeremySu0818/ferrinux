# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** remains the registered prerequisite of `workers` and stays
**recheck**. A focused RCU slab-overflow correction is in the candidate:
`__slab_free` and shrink no longer reject a committed TYPESAFE discard at the
inline queue cap; detached slabs use the FIFO continuation. The free and
three-slab shrink regressions pass, as do SLUB debug/release (264 tests each),
formatting, Clippy, and the SLUB-init/reclaim/SMP/offline pinned oracles.
See `docs/evidence/smp-locking/rcu-slab-overflow-20261228/README.md`.
The earlier `smp-queue-20261228a` QEMU 20/20 and 82/82 Miri results are
historical; this candidate has no new payload, Miri, or live-SMP verification.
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
python3 tools/tests/context.py smp mm/slub.c:5801-5905 rust/mm/slub/src/sheaf.rs:1571-1690 rust/mm/slub/tests/free_tests.rs:1525-1595
```

Keep future work local unless separately authorized.
