# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
Implementation revision `cec7288dce975431d4b03d80315689f856b94ab8`.

**Active ID `smp`** remains the registered prerequisite of `workers` and stays
**recheck**. The live-record and shared-detach increments make the two
SLUB-overlaid `PageObj` words atomic without changing their layout, add a shared
`FreelistRecord` view, use atomic single-word loads for `objects`/`inuse`/
`frozen`/`freelist_head`, and let `freelist_detach` use a shared model borrow.
Pair consumers retain a coherent CAS snapshot. Same-live-slab conflict,
reader/writer, and production-detach regressions pass; disposable two-load
mutations fail with mixed generations. SLUB debug and release pass 244 tests
each, the staged workspace gate passes 1,852 tests, focused Miri passes 7/7
with zero ignored, SLUB Clippy/formatting and touched-file buddy formatting
pass, and the SMP/reclaim/slub-init/offline differentials pass. Full buddy
formatter diagnostics are unchanged from the clean baseline. An optimized
inline-asm register collision found by the release run is fixed and retained in
evidence. See `docs/evidence/smp-locking/README.md` for commands, raw logs and
limits. Payload build/`xtask verify`, the pinned-QEMU **20/20** matrix, and the
final six-target Miri pool (**87/87**, zero ignored) pass for the preceding
revision. A page-type membership increment now passes 245 SLUB tests in each
profile, 1,853 workspace tests, 8/8 focused Miri, and a pinned-QEMU **20/20**
matrix; its final six-target pool passed **88/88** for revision `ed435ac`.
An IRQ-work ownership increment
now passes 4/4 focused Miri, 245 SLUB tests in each profile, 1,856 workspace
tests, and a pinned-QEMU **20/20** matrix; its full six-target Miri pool passed **88/88** for revision `5e32efa`.
A locked deferred queue increment now passes 247 SLUB tests in each profile,
1,858 workspace tests, 26/26 focused Miri, and a pinned-QEMU **20/20** matrix;
its full six-target pool passed **90/90** for revision `2bfce4b`.
`SharedSlub` whole-state mutation remains serialized, not SMP. Signed
`PageObj::ref_count` uses relaxed `AtomicI32`; current and explicit CPU
defer/delivery and object/RCU readers use the read guard with atomic
preemption accounting. Buddy/SLUB debug+release pass 155/255 tests,
workspace passes 1,867, and the complete six-target Miri pool passes
**98/98** for this snapshot. The fresh matrix passes 20/20 after one
truncated-boot retry. Full `object_free_corpus` Miri remains unverified;
runtime refcount RMW, parallel scheduling/sheaf ownership, other non-pair
fields, and hotplug remain open. QEMU 11.2 drift is environmental.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, non-pair record
readers, live sheaf scheduler callers, and CPU-hotplug execution>

Caller audit: the shared `IrqWork` pending transition, locked `DeferredWork`
queue, and serialized `SharedSlub` owner are implemented, but `__slab_free`,
optimistic return, and partial-node allocation still require `&mut SlubState`/
`&mut BuddyObjModel` for freepointer and node-list/sheaf ownership. Per-CPU
parallel scheduler execution and sheaf allocator ownership need the same
ownership redesign; no further pair-only shared caller is safe without it.
Next, design that split and integrate real per-CPU scheduler/IRQ execution,
while auditing non-pair record reads. Do not close `smp` from host tests or the
boot matrix alone.

`workers` also remains `recheck`: commit `777018d498ac3e2df15b19463dd2074ddc78b3ab`
preserves deferred-vfree ownership on scheduling failure, but the real system
workqueue owner and live vmalloc producer/caller are still missing. `offline`
remains `recheck`: commit `5c292523a567510e004f622a7dd622dd120d7fed` adds the
fixed-state CPUHP registry and serialized dispatcher, while the live payload
CPU-hotplug caller and full architecture rollback remain open. `flush` stays
`recheck`; no fixture or boot matrix is being used to close any row.

```sh
python3 tools/tests/context.py smp mm/slab.h:82-149 rust/mm/slub/src/slabmem.rs:351-458 rust/mm/slub/tests/freelist_atomic_tests.rs:122-241
```

Operator authorized pushing this review and its ancestors to origin/main.
Future work stays local unless separately authorized.
