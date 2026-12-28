# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

The candidate includes relock, detached-freelist bounds, and the promoted bulk
partial-failure regression; see `docs/evidence/smp-locking/rcu-slab-overflow-20261228/`.
Fresh debug workspace job `1430f3194546` passed 1,898 tests with an exact
staged-input match. The promoted `free_tests` target passes 23/23 in debug and
release; the two detached-input regressions also pass, with formatting,
Clippy, and 41 repository tests. Earlier native and Miri receipts are
historical. Older Miri job `1331f1ee2a9b` remains in `sheaf_tests`; the full
native crate is deferred until memory is safe. Release workspace, full current
SLUB Miri plus `free_tests`, payload, and QEMU remain required. The
oversize-prefill representation remains open in the registered obligations.
`smp` stays recheck; QEMU remains 11.1.4.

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
