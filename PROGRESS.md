# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.

**Active ID `smp`** is the registered prerequisite of `workers`.
The current increment adds atomic freelist/counter compare-exchange and retry
loops, caller-held node-list locking, and `SharedOwner` atomic ownership cells
with owner-aware scoped migration. Real-thread contention, record conflict,
ownership, lock-balance, workspace/release, Miri, differential, payload, and
QEMU checks pass. The `smp-atomic-final-20261226a` matrix passed **20/20**, all
boots reaching the model; image SHA-256
`847ce74e8c77535c794efc4488564bd9ab45dc08a5b689813fe3e2aa34fd3a64`.
These are partial results, not `smp` closure.

Miri now runs independent targets concurrently and allocates sparse test
backing per request. The four full targets passed 49/49 on this revision's
source and 51/51 with pending SLUB edits. See
`docs/evidence/smp-locking/miri-parallel.md` for timings and limitations.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, read-side atomic
conversion for every record reader, and CPU-hotplug execution>

Next: finish the remaining read-side atomic conversion and real SMP scheduler
integration. The new atomic pair and ownership operations are verified, but
they do not prove full SMP behavior.

`workers` also remains `recheck`: commit `777018d498ac3e2df15b19463dd2074ddc78b3ab`
preserves deferred-vfree ownership on scheduling failure, but the real system
workqueue owner and live vmalloc producer/caller are still missing. `offline`
remains `recheck`: commit `5c292523a567510e004f622a7dd622dd120d7fed` adds the
fixed-state CPUHP registry and serialized dispatcher, while the live payload
CPU-hotplug caller and full architecture rollback remain open. `flush` stays
`recheck`; no fixture or boot matrix is being used to close any row.

```sh
python3 tools/tests/context.py smp mm/slub.c:3048-3093 rust/mm/slub/src/sheaf.rs:840-920 rust/mm/slub/tests/flush_tests.rs:226-326
```

No push, publication, or deployment.
