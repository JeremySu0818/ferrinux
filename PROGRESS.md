# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Prior allocator gates and preflight receipts are under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/`.
Earlier directional recovery has native debug/release and Clippy passes.
Debug/release workspace jobs passed 1,954 tests for the VMA caller fixes through
`remap_file_pages` and merge recovery; affected Miri remains pending. Brk-overlap
jobs `1f211c36941e`/`eba843ae0cef` each passed 1,954 tests. Early/partial
`do_mprotect` recovery passes native debug/release; debug/release workspace jobs
`6941379d4545`/`01814f563120` each passed 1,954 tests. The brk attribute/merge
candidate passes native debug/release; debug/release workspace jobs
`6db9564e0522`/`e3d4ca3e1972` each passed 1,954 tests. Sticky merge candidate
passes native debug/release; workspace job `f5b9d08ab411` passed 1,954 tests.
Sticky debug/release jobs `f5b9d08ab411`/`880bc7188ac8` each passed 1,954 tests.
`replace_all` preflight probes pass; post-preflight failure injection, affected
Miri, and unmodeled merge attributes remain open. Allocator/VMA recovery is not
closed. Handoff:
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
