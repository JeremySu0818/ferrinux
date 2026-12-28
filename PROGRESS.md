# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Prior allocator gates and preflight receipts are under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/`.
Earlier directional recovery has native debug/release and Clippy passes.
Debug/release workspace jobs passed 1,954 tests for `do_madvise`, intersection,
`do_mprotect`, `do_brk`, `do_mlock`, and address selection. The current
`remap_file_pages` candidate has a scratch regression and native passes. Debug
workspace job `9ff22d407b13` and full release workspace job `9237f92f700c`
passed 1,954 tests at revision `c202b3ba`; affected Miri runs remain pending. The current
merge-recovery candidate has scratch before/after regressions and native passes.
Debug workspace job `c6d746e7201c` and full release workspace job `b9b85fbcab7a`
passed 1,954 tests at revision `97348e22`; affected Miri runs remain pending.
`do_brk` and early `do_mprotect` merge callers remain follow-up. The brk-overlap
candidate has native passes and debug workspace job `1f211c36941e` passed 1,954
tests with matching staged inputs; its full release workspace and affected Miri
runs remain pending. Allocator/VMA recovery is not closed. Handoff:
`python3 tools/tests/local_paths.py handoff`.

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

Jobs: docs/engineering/job-delivery.md.
