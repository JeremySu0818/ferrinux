# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.

**Active ID `smp`** is the registered prerequisite of `workers`.
Commit `44ac3c93b5f2006e33fdabb28fc78acc9f854131` adds checked scoped CPU
migration. `SlubState::migrate_to` and `with_cpu` now guard scoped CPU switches in the
flush callback and deferred-work barrier. Locked-CPU migration is rejected
without changing ownership; normal switches restore the previous CPU, and
callback/restoration failures remain observable. The new regressions, all 24
flush tests, SMP/offline/reclaim differentials, workspace/release tests,
Miri, payload verification, and the `smp-migration-20261226a` QEMU 11.1.4
matrix (**20/20**, image SHA-256
`c9bf5d536d7ccec1748216abb6f1126dffce9dad7407ffd657fe9bd1c83f4d4e`)
pass. These are partial results, not `smp` closure.

Blocked workers on smp <real SMP scheduling, per-CPU lock ownership tags,
IRQ interleaving, and atomic freelist retries>

Next: build the shared atomic freelist/cmpxchg and SMP ownership model.  The
current direct freelist apply is a recorded single-threaded reduction, not a
contention proof.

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
