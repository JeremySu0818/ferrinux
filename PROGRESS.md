# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. At `e2472cc9`,
TYPESAFE slabs extend the FIFO at capacity during free and shrink.
Workspace 1,882, SLUB 270 per profile, four oracles, Clippy and QEMU 20/20
passed. Both overflow differentials and negative controls reproduced.
See `docs/evidence/smp-locking/rcu-slab-overflow-20261228/README.md`.

Legacy Miri `413660b342f8` failed; RCU/shrink remain unverified. Commit
`537b67fc` landed partial collection. The staged node-refill increment
generalizes node-level refill over `SlabFreeState` and adds shared entries and
a regression. Workspace 1,886 and SLUB 274 per profile passed; four pinned
oracles passed. Current Miri `e9d926078356` passed 45/45 (2 partial/refill +
43 defer) and `1edd6c79c096` passed 45/45 small targets, all with matching
inputs. Sheaf Miri remains required; preliminary `17df357afa65` is stale. The
model-guard mutant remained native-green, so independent model concurrency is
unverified. Details: `docs/evidence/smp-locking/scheduler-ownership-next.md`.

Next: verify shared refill conflict fallback and the unlocked replacement
window, then audit non-pair readers and live scheduler/IRQ callers. The
regression is not live SMP proof; QEMU remains 11.1.4.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, non-pair record
readers, live sheaf scheduler callers, and CPU-hotplug execution>

Partial collection and node-level refill have shared node/model guards. Full
refill fallback, conflict verification, non-pair reads, and live scheduler/IRQ
remain open; `smp` stays recheck until real execution is verified.

Keep `workers`, `offline` and `flush` in recheck. Live system workqueue,
vmalloc and CPU-hotplug producers and full rollback remain open.

```sh
python3 tools/tests/context.py smp mm/slub.c:7361-7430 rust/mm/slub/src/sheaf.rs:2252-2358 rust/mm/slub/tests/smp_partial_collection.rs:373-428
```

Keep future work local unless separately authorized.
