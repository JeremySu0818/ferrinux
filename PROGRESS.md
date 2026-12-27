# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
Implementation revision `7a3ef8f1331e404543d82cae8d79a379b4c65d95`.

**Active ID `smp`** remains the registered prerequisite of `workers` and stays
**recheck**. Earlier increments through `75acd61` passed 98/98 Miri and a
20/20 matrix.

Partial bulk collection holds the node lock across scan/move, supports
`allow_spin`, and preserves empty contexts: 24 sheaf tests, 258 SLUB tests per
profile, 1,870 workspace tests, differentials, and payload build/verify pass
(`baba81c3…558e`); matrix 20/20 (`flag256` retry), Miri 101/101.
`object_free_corpus` Miri is unverified after a bounded SIGTERM timeout
(`object-free-corpus-timeout.txt`).

Delivery election excludes reclaim until the active owner finishes; BUSY
completion, IRQ restoration, and owner release prevent stale cleanup overlap:
35 defer tests, 260 SLUB tests per profile, 1,872 workspace tests,
differentials, and payload build/verify pass (`cdac5482…178`); matrix 20/20
(`reg512` retry), Miri 103/103.

Empty-slab discard decrements node counters after list-lock release; the
disposable ordering probe passes: 24 sheaf tests, 260 SLUB tests per profile,
1,872 workspace tests, differentials, and payload build/verify pass
(`ec91d578…c4b9`); matrix 20/20 (`reg2048` retry). The full discard Miri pool
is unverified after a bounded SIGTERM timeout (`discard-order-miri-timeout.txt`);
the focused `sh8_free_core` Miri regression passed 1/1 in 67.81s.

The per-CPU IRQ word is now sequential-consistency atomic; the elected
delivery owner restores and releases it under the shared read guard, while
whole-state/model mutation remains write-guarded. The frozen snapshot passes
35 defer tests, 260 SLUB tests per profile, and 1,872 workspace tests;
differentials and payload build/verify pass (`24df746f…4c37`). Its QEMU matrix
passed 20/20 with one bounded `reg2048` retry; its Miri pool is pending.

Next audit: split per-CPU sheaf/CPU ownership from shared node-list and
buddy-model ownership for `__slab_free`, optimistic return, and partial
allocation (`scheduler-ownership-next.md`). The distinguishing case is same-cache two-CPU alloc/free with
independent sheaves and a node-partial update. QEMU 11.2 drift is environmental.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, non-pair record
readers, live sheaf scheduler callers, and CPU-hotplug execution>

Caller audit: partial-bulk scanning now holds the node lock and has blocking/
trylock regressions. The shared `IrqWork` pending transition, locked
`DeferredWork` queue, and serialized `SharedSlub` owner are implemented, but
`__slab_free`, optimistic return, and shared sheaf/model ownership still
require `&mut SlubState`/`&mut BuddyObjModel`. Per-CPU parallel scheduler
execution and sheaf allocator ownership need the same ownership redesign; no
further pair-only shared caller is safe without it. Next, continue that split
and integrate real per-CPU scheduler/IRQ execution while auditing non-pair
record reads. Do not close `smp` from host tests or the boot matrix alone.

`workers` also remains `recheck`: commit `777018d498ac3e2df15b19463dd2074ddc78b3ab`
preserves deferred-vfree ownership on scheduling failure, but the real system
workqueue owner and live vmalloc producer/caller are still missing. `offline`
remains `recheck`: commit `5c292523a567510e004f622a7dd622dd120d7fed` adds the
fixed-state CPUHP registry and serialized dispatcher, while the live payload
CPU-hotplug caller and full architecture rollback remain open. `flush` stays
`recheck`; no fixture or boot matrix is being used to close any row.

```sh
python3 tools/tests/context.py smp mm/slub.c:5801-5905 rust/mm/slub/src/sheaf.rs:1571-1690 rust/mm/slub/tests/free_tests.rs:1527-1598
```

Operator authorized pushing this review and its ancestors to origin/main.
Future work stays local unless separately authorized.
