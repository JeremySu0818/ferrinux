# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Earlier native/workspace receipts are under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/`; release workspace
`82d90e0fa156` passed 1,918 tests and debug workspace `2852a4862d57` passed 1,922.

The zone/order preflight covers immediate free, deferred enqueue, shrink, and
direct `free_slab`. Jobs `75eaf1018ad7` and `336fb58c0e32` passed 312 and 314
tests per profile for their snapshots. The combined affected targets pass in
both profiles; debug workspace `1ebf8c9ff83c` passed 1,926 tests. The live
alignment/range candidate passes 27 free, 15 RCU, 51 sheaf, 17 shrink, and 22
slab tests in both profiles; full native job `84890fc8d4e6` passed 316/profile;
debug workspace `e8f54db0c432` passed 1,928. PCP native `79ac3d8adceb`
passed 318/profile; debug workspace `1b31ae23362a` passed 1,930. RCU `75193a1877f0`
passed 319/profile; debug workspace `08d8f01cc115` passed 1,931. Prefetch empty-pop
is scratch-tested; Maple Tree integration remains open.
Evidence: `docs/evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/`.
Failed snapshot `8305f362ed54` lacked `tools/oracle`; the live retry supplied it.

Miri `8b31651910f6` failed with signal 9 in `sheaf_tests`; see the archived
`miri-failed-8b31651910f6-20261228/` evidence. Fresh Miri, release workspace,
payload, and QEMU remain open; heavy gates await memory headroom. Public-bulk
recovery, prefill/Maple Tree, and SMP/IRQ/hotplug stay open. `smp` stays recheck;
QEMU remains 11.1.4.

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
