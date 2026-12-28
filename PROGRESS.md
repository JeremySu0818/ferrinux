# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Earlier native/workspace receipts are under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/`; release workspace
`82d90e0fa156` passed 1,918 tests and debug workspace `2852a4862d57` passed 1,922.

Earlier zone/order/RCU preflight gates passed; detailed receipts are linked below.
Bulk fast-prefix cleanup passes 320 SLUB tests/profile; refill/public-bulk/internal-flush
preflights pass 321/322 per profile; PCS/non-sheaf underflow preflights pass
323/324 per profile. Workspace results: 1,932 (`ddb87e8d084a`),
1,933 (`75a7c5c0554a`), 1,934 (`212d3a49f41e`), and internal-flush 1,934
(`b8ff48943a7e`), plus PCS underflow 1,935 (`0dd2f4c3d667`) and non-sheaf
underflow 1,936 (`feadaf23db6a`). Prefetch/Maple Tree remain open.
Evidence: `docs/evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/`.
Failed snapshot `8305f362ed54` lacked `tools/oracle`; the live retry supplied it.

Miri `0be734f1ad96` failed in `defer_tests`: a whole-state retag raced an
atomic owner unlock at `shared.rs:447`; nine targets passed 149 tests and three
were unreached. The CAS rwlock repair passes focused/deferred/partial Miri,
two shared sheaf cases, native debug/release (324 each), and a 1,936-test
workspace gate. Evidence:
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/shared-lock-20261228/`.
Release workspace,
payload, QEMU, public-bulk, prefill/Maple Tree, and real SMP/IRQ/hotplug remain
open; `smp` stays recheck and QEMU remains 11.1.4.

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
