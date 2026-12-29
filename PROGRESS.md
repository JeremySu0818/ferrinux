# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Latest SMP recovery adds the caller/GP `rcu_data` split, per-task CPU
projection, blocked-reader preflight, and active-migration guard. Final
affected suites pass 386 tests per profile; full debug and release workspaces
each pass 2,043 tests in 355 clean result blocks, and the proper four-corpus
oracle passes with x8 identical repeats. Final release job `db7d7b02f45b`
passed and was acknowledged after raw-log inspection. Evidence:
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/smp-caller-gp-20261229/`.
The earlier caller-only candidate is superseded by the remote-reader
false-completion fix. `smp` remains recheck: live RCU-bank initialization,
real scheduler/IRQ/migration/hotplug execution, and Miri remain open.

Prior allocator/VMA evidence remains under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/`
and `docs/evidence/directional-munmap-20261228/`. Allocator/VMA recovery,
ctor/registry, payload/QEMU, public-bulk, and Maple Tree work remain open.
Miri admission remains blocked at the last recorded 7,985 MiB available vs
13,312 required; affected Miri and live page-table/`VM_ACCOUNT` verification
remain open. Handoff: `python3 tools/tests/local_paths.py handoff`.

The earlier `0be734f1ad96` Miri failure and CAS rwlock repair are recorded under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/shared-lock-20261228/`.
Refcount/DONTUNMAP 2,038; reader final 2,039+oracle-pass; latest SMP candidate
2,043+oracle-pass; ctor recheck; payload, QEMU, public-bulk,
prefill/Maple Tree, and SMP/IRQ/hotplug remain open; `smp` recheck (init
blocker), QEMU 11.1.4.

Blocked workers on smp <live RCU-bank initialization, real SMP scheduling,
IRQ interleaving, task migration, non-pair record readers, and CPU-hotplug
execution>

Full refill fallback, non-pair reads, and live scheduler/IRQ remain open;
`smp` stays recheck until real execution is verified.

Keep `workers`, `offline` and `flush` in recheck. Live system workqueue,
vmalloc and CPU-hotplug producers and full rollback remain open.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:3509-3529 rust/kernel/task/src/lib.rs:393-480 rust/kernel/task/tests/smp_reader_context.rs:8-123
```

Jobs: docs/engineering/job-delivery.md.
