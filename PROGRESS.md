# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
Implementation revision `caecc755bc11a576b7723673eb7ec5ab7e0df8ba`.

**Active ID `smp`** remains the registered prerequisite of `workers` and stays
**recheck**. Earlier atomic/shared-delivery increments are committed through
`75acd61`; their final six-target Miri pool passed 98/98 and matrix 20/20.

Partial bulk collection now holds the node lock across scan/move, supports
`allow_spin`, validates before mutation, and preserves empty contexts. The
frozen snapshot passes 24 sheaf tests, 258 SLUB tests in each profile, and
1,870 workspace tests; differentials and payload build/verify pass
(`baba81c3…558e`). The pinned-QEMU matrix passed 20/20 with one bounded
`flag256` retry; the full six-target Miri pool passed **101/101** with zero
ignored.
`object_free_corpus` Miri remains unverified after a bounded SIGTERM timeout
(`object-free-corpus-timeout.txt`). Runtime refcount RMW, parallel
scheduling/sheaf ownership, other non-pair fields, and hotplug remain open.
QEMU 11.2 drift is environmental.

Delivery election now excludes a reclaim until the active owner finishes;
BUSY completion, IRQ restoration, and owner release are ordered to prevent
stale cleanup overlap. The frozen snapshot passes 35 defer tests, 260 SLUB
tests in each profile, and 1,872 workspace tests; differentials and payload
build/verify pass (`cdac5482…178`). Its QEMU matrix passed 20/20 with one
bounded `reg512` retry; its full six-target Miri pool passed **103/103**
with zero ignored.

Empty-slab discard now decrements node counters after releasing the node
list lock, matching the pin; the disposable before/after ordering probe passes.
The frozen snapshot passes 24 sheaf tests, 260 SLUB tests in each profile,
and 1,872 workspace tests; differentials and payload build/verify pass
(`ec91d578…c4b9`). Its QEMU matrix passed 20/20 with one bounded `reg2048`
retry; its Miri pool is pending.

Read-only next audit: `SharedSlub` still serializes the whole state/model.
The next split must give per-CPU sheaf/CPU ownership separate guards from
shared node-list and buddy-model ownership; `__slab_free`, optimistic return,
and partial allocation need explicit freepointer-backing and node/sheaf
ownership. A same-cache two-CPU alloc/free with independent sheaves and a
node-partial update is the distinguishing case. The discard Miri pool, QEMU
matrix, and direct `object_free_corpus` Miri shell are still running.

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
