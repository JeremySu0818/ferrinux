# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Prior allocator gates and preflight receipts are under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/`.
Earlier directional recovery has native debug/release and Clippy passes.
The remap target/check_prep/overlap/fixed-target/multi-VMA/zero-length/capacity/lock
fixes add fifteen regression tests; native debug/release pass 27 lib and 60
integration tests each, Clippy passes, and debug/release workspace gates pass
1,968 tests. Earlier VMA workspace gates passed 1,954 tests. An unrelated
`llist::del_all` workspace failure passed alone on candidate and base; the retry passed.
Miri admission remains blocked: 5,280 MiB available < 13,312 MiB required;
stale job `fb1867c92eb6` failed with SIGKILL and has `matches_index: false`.
Post-preflight failure injection, lock-clear rollback/dual-error ownership,
affected Miri, unmodeled merge attributes, unfaulted-anonymous self-merge/pgoff
state, and the move-path differential conflict remain open. No production
global merge callers remain. Allocator/VMA recovery is not closed.
Handoff:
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
