# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.

**Active ID `smp`** is the registered prerequisite of `workers`.
The current increment replaces direct `__slab_try_return_freelist` writes with
the pinned one-attempt CAS under `list_lock`, and adds `free_refill_remainder`
to preserve and free the detached remainder on conflict. The exact-source SLUB
suite (21 sheaf tests), **1,845 workspace tests**, release, Clippy, and the
SMP/offline/reclaim/init differentials pass. The `smp-try-return-20261226a`
payload passed `xtask verify` and its QEMU 11.1.4 matrix passed **20/20**, all
boots reaching the model; image SHA-256
`1abeb616640ce5b9a858a8d0d6c76e7fb3890a1557719738cc2f606ad6940b20`.
The four full Miri targets passed 51/51 before the final test-only
tail assertion. The strengthened case also passed under Miri. See `docs/evidence/smp-locking/README.md` for the staged
workspace run and `miri-parallel.md` there for timing and limitations.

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
python3 tools/tests/context.py smp mm/slab.h:82-149 rust/mm/slub/src/slabmem.rs:337-449 rust/mm/slub/tests/freelist_atomic_tests.rs:1-68
```

No push, publication, or deployment.
