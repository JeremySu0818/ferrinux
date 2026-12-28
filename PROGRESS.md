# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Local partial commits include the deferred-preflight, main-batch unlock, and
verification receipts with the enabled hook. Release workspace `82d90e0fa156`
passed 1,918 tests in the release profile at `dc769f94` with zero failed or
ignored cases; its raw log and identity receipt are under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/main-unlock-20261228/`.
Earlier receipts are in that directory. Barn preflight `107f9378` and combined
immediate-free `da634411` evidence is under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/`.
Live affected targets and full native 310/310 pass in both profiles; exact-HEAD
debug workspace `2852a4862d57` passed 1,922 tests with matching staged identity.
Its last-free and shrink regressions are covered, but the full buddy-failure
matrix remains open. A separate `refill_sheaf_from_barn` scratch candidate
passes 55/55 sheaf tests in both profiles; caller integration and full
native/workspace verification remain open.

Miri `8b31651910f6` failed with signal 9 in `sheaf_tests`; raw evidence is
archived under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/miri-failed-8b31651910f6-20261228/`;
fresh current Miri (`free_tests`/`shrink_tests`), release workspace for the
combined candidate, payload, and QEMU remain open; heavy gates are deferred at 1.4Gi available memory. Public-bulk remainder recovery,
prefill/Maple Tree, and SMP/IRQ/hotplug stay open. `smp` stays recheck; QEMU
remains 11.1.4.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, non-pair record
readers, live sheaf scheduler callers, and CPU-hotplug execution>

Full refill fallback, non-pair reads, and live scheduler/IRQ remain open;
`smp` stays recheck until real execution is verified.

Keep `workers`, `offline` and `flush` in recheck. Live system workqueue,
vmalloc and CPU-hotplug producers and full rollback remain open.

```sh
python3 tools/tests/context.py smp mm/slub.c:7361-7430 rust/mm/slub/src/sheaf.rs:1828-1910 rust/mm/slub/tests/smp_partial_collection.rs:433-536
```

Keep future work local unless separately authorized.
