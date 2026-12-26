# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
Implementation revision `c35abd9a7bb7b0aceeb363c04cb3a8d83db76c91`.

**Active ID `smp`** remains the registered prerequisite of `workers` and stays
**recheck**. The live-record increment makes the two SLUB-overlaid `PageObj`
words atomic without changing their layout, adds a shared `FreelistRecord`
view, and uses atomic single-word loads for `objects`/`inuse`/`frozen`/
`freelist_head` while pair consumers retain a coherent CAS snapshot. New
same-live-slab conflict and reader/writer regressions pass; a disposable
two-load mutation fails with mixed generations. SLUB debug and release pass
243 tests each, the staged workspace gate passes 1,851 tests, focused Miri
passes 6/6 with zero ignored, SLUB Clippy/formatting
and touched-file buddy formatting pass, and the SMP/reclaim/slub-init/offline
differentials pass. Full buddy formatter diagnostics are unchanged from the
clean baseline. An optimized inline-asm
register collision found by the release run is fixed and retained in evidence.
See `docs/evidence/smp-locking/README.md` for commands, raw logs and limits.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, non-pair record
readers, live scheduler callers, and CPU-hotplug execution>

Next, integrate the shared record view and shared CAS operation into actual
per-CPU scheduler/IRQ callers and audit the remaining non-pair record reads.
Do not close `smp` from host tests or the boot matrix alone.

`workers` also remains `recheck`: commit `777018d498ac3e2df15b19463dd2074ddc78b3ab`
preserves deferred-vfree ownership on scheduling failure, but the real system
workqueue owner and live vmalloc producer/caller are still missing. `offline`
remains `recheck`: commit `5c292523a567510e004f622a7dd622dd120d7fed` adds the
fixed-state CPUHP registry and serialized dispatcher, while the live payload
CPU-hotplug caller and full architecture rollback remain open. `flush` stays
`recheck`; no fixture or boot matrix is being used to close any row.

```sh
python3 tools/tests/context.py smp mm/slab.h:82-149 rust/mm/slub/src/slabmem.rs:351-458 rust/mm/slub/tests/freelist_atomic_tests.rs:80-195
```

Operator authorized pushing this review and its ancestors to origin/main.
Future work stays local unless separately authorized.
