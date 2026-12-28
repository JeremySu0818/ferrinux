# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Local partial commits `c60bd57d7805502bf263fb99f3937e2b5496815d`,
`3b2f4bc142d255d753a3f057e7fad9cfeb8d4edb`, and
`c089c98a6dba09eeb7e57c1886d797b8ad94fec8` preserve verified units with the
enabled hook. Release workspace, current Miri, payload, and QEMU remain open.

The committed candidate shares remainder restoration across main and unused
flushes. A new oversize charged-storage representation is staged, preserving the
normal inline layout and exactly-once release; see
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/`. Workspace `763dcb7b6da6`
passed 1,914 tests and native `2c1b8c1628d0` passed 302 in each profile with
exact staged-input matches on the representation and cleanup snapshot; earlier
receipts are historical. Current affected targets pass `sheaf_tests` 50/50,
`free_tests` 23/23, and RCU 13/13 in debug and release, including pool-overflow
cleanup and retry; formatting, Clippy, and 41 repository tests pass. Miri
`8b31651910f6` runs on an older snapshot; its `sheaf_tests` was progressing at
about 11 GiB RSS at last inspection. Wait for it before release workspace or
fresh Miri. Full current SLUB Miri plus `free_tests`, payload, and QEMU remain
required. Oversize prefill and Maple Tree integration remain open pending safe
bulk refill/free sinks and a real consumer. Other post-commit failure injection
stays registered. `smp` stays recheck; QEMU remains 11.1.4.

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
