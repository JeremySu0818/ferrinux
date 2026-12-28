# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Local partial commits `c60bd57d7805502bf263fb99f3937e2b5496815d`,
`3b2f4bc142d255d753a3f057e7fad9cfeb8d4edb`, `c089c98a6dba09eeb7e57c1886d797b8ad94fec8`,
and `0e9e426c1da46900746f1c8a412b81997ee9f188` preserve verified units with the
enabled hook. Release workspace, current Miri, payload, and QEMU remain open.

The candidate includes remainder restoration, oversize charging, and deferred-
continuation preflight for `__slab_free` and shrink; see
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/post-dec-deferred-preflight-20261228/`.
Earlier receipts are historical. Workspace `b2f66cf2ec87` passed 1,917 tests
with an exact staged match (`248761511b5d…`); scratch native passed 305/profile,
and live affected targets plus 41 harness tests pass. Native `0c309395eb40`
failed from stale scratch-target artifacts; clean native `0d1581700fd5` passed
305 debug and 305 release tests with clean-target identity.
Release workspace, Miri (`free_tests`/`shrink_tests`), payload, and QEMU remain
open. Older Miri `8b31651910f6` is historical; wait for safe memory. Immediate-
free/barn/public-bulk recovery, prefill/Maple Tree, and SMP/IRQ/hotplug stay open.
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
