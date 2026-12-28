# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Local partial commits `c60bd57d7805502bf263fb99f3937e2b5496815d` and
`3b2f4bc142d255d753a3f057e7fad9cfeb8d4edb` preserve verified units with the
enabled hook. Release workspace, current Miri, payload, and QEMU remain open.

The candidate shares remainder restoration across main and unused flushes,
preserving untouched prefixes and original order; see
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/`. Workspace `10c68acd3d04`
passed 1,911 tests and native `9bea235d2abb` passed 299 in each profile with
exact staged-input matches on the current snapshot; earlier receipts are
historical. Affected targets pass `sheaf_tests` 47/47, `free_tests` 23/23, and
RCU 13/13 in debug and release; formatting, Clippy, and 41 repository tests
pass. Prefix/order, post-CAS, retry, and invalid-address regressions failed in
scratch before their fixes and pass now. Miri `8b31651910f6` runs on an older
snapshot; its `sheaf_tests` was progressing at about 11 GiB RSS at last
inspection. Wait for it before release workspace or fresh Miri. Full current
SLUB Miri plus `free_tests`, payload, and QEMU remain required. Oversize prefill
and remaining post-commit failure injection stay registered. `smp` stays
recheck; QEMU remains 11.1.4.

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
