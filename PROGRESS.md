# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. At `e2472cc9`,
TYPESAFE slabs extend the FIFO at capacity during free and shrink.
Workspace 1,882, SLUB 270 per profile, four oracles, Clippy and QEMU 20/20
passed. Both overflow differentials and negative controls reproduced.
See `docs/evidence/smp-locking/rcu-slab-overflow-20261228/README.md`.

Legacy Miri `413660b342f8` failed; RCU/shrink remain unverified. Commit
`537b67fc` landed shared partial collection over `SlabFreeState`, with
node/model-guarded entries and `smp_partial_collection`. Workspace 1,885 and
SLUB 273 per profile passed; pinned SMP/reclaim differentials and the 41-test
repository harness passed. Focused Miri `7c60b2a45c3a` passed 1/1; defer
`9e82199e96ca` passed 43/43 and small SMP batch `c0de15ac6129` passed 45/45,
all with matching inputs. Sheaf Miri remains required. Preliminary Miri
`17df357afa65` has a stale snapshot. A disposable model-guard removal
mutant remained native-green because both operations hold the node guard;
independent model concurrency is unverified. Earlier results and long-job
instructions are in the evidence directory and `jobs.py`.

Next: generalize shared refill detach/optimistic fallback, then audit non-pair
record readers and live scheduler/IRQ callers. The new regression checks
identities, links, and leftover ownership; it is not live SMP proof. See
`docs/evidence/smp-locking/scheduler-ownership-next.md`; QEMU remains 11.1.4.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, non-pair record
readers, live sheaf scheduler callers, and CPU-hotplug execution>

Partial collection now has shared node/model guards. Refill detach/fallback,
non-pair reads, and live scheduler/IRQ execution remain open; `smp` stays
recheck until real execution is verified.

Keep `workers`, `offline` and `flush` in recheck. Live system workqueue,
vmalloc and CPU-hotplug producers and full rollback remain open.

```sh
python3 tools/tests/context.py smp mm/slub.c:3820-3887 rust/mm/slub/src/sheaf.rs:1943-2056 rust/mm/slub/tests/smp_partial_collection.rs:219-338
```

Keep future work local unless separately authorized.
