# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.

**Active ID `smp`** is the registered prerequisite of `workers`.
The review fixes make shared and serialized SLUB locks exclude each other,
read both freelist words in one transaction, and run teardown at the starting
CPUHP state. The Miri runner rejects skipped tests. SLUB debug and release
(241 each), Clippy, 1,849 workspace tests and SMP/offline/reclaim/init
differentials passed. Six full Miri targets passed 84/84 with zero ignored.
The `smp-review-20261227a` payload passed verification
and QEMU 11.1.4 (20/20). See `docs/evidence/smp-locking/README.md` for
the four reproductions, test logs and limits.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, read-side atomic
conversion for every record reader, and CPU-hotplug execution>

Next, trace `slabmem::pair_snapshot` through `objects`, `inuse`, and
`freelist_head`. Distinguish exclusive reads from shared record access.
Test a reader during a conflicting update on the same live slab. The current
threaded pair tests exercise separate storage. Scheduler integration remains open.

`workers` also remains `recheck`: commit `777018d498ac3e2df15b19463dd2074ddc78b3ab`
preserves deferred-vfree ownership on scheduling failure, but the real system
workqueue owner and live vmalloc producer/caller are still missing. `offline`
remains `recheck`: commit `5c292523a567510e004f622a7dd622dd120d7fed` adds the
fixed-state CPUHP registry and serialized dispatcher, while the live payload
CPU-hotplug caller and full architecture rollback remain open. `flush` stays
`recheck`; no fixture or boot matrix is being used to close any row.

```sh
python3 tools/tests/context.py smp mm/slab.h:82-149 rust/mm/slub/src/slabmem.rs:339-458 rust/mm/slub/tests/freelist_atomic_tests.rs:1-87
```

Operator authorized pushing this review and its ancestors to origin/main.
Future work stays local unless separately authorized.
