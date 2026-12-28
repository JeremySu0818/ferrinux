# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Local partial commits include the deferred-preflight implementation and
verification receipts with the enabled hook. Release workspace, current Miri,
payload, and QEMU remain open.

The candidate includes remainder restoration, oversize charging, deferred-
continuation preflight, and main-batch unlock preflight; see
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/main-unlock-20261228/`.
Live full native passes 306/profile and affected targets plus 41 harness tests;
formatting and Clippy pass. Workspace `77792a197dfc` passed 1,918 tests with
exact HEAD/input identity at `724b5b8b`. Release workspace, Miri (`free_tests`/`shrink_tests`), payload,
and QEMU remain open on the current HEAD. Miri `8b31651910f6` failed with signal
9 in `sheaf_tests`; raw evidence is archived under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/miri-failed-8b31651910f6-20261228/`;
fresh current Miri remains required. Immediate-free/barn/public-bulk recovery,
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
