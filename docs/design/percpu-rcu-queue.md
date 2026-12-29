# Per-CPU SLUB RCU queues and barrier dispatch

Status: CPU-owned callback storage, all-possible-CPU SLUB barrier dispatch, and
inline offline queue migration are implemented and host-verified.  Linked slab
continuations and the kernel RCU `rcu_barrier_entrain` helper/state are covered
by `docs/design/offline-linked-migration.md`; this is not complete offline or
live-hotplug closure.  See `docs/design/offline-inline-migration.md` for the
original inline protocol.

## Ownership mismatch and counterexample

`SlubState` previously had one `RcuQueue`, so an enqueue made while
`current_cpu = 1` populated the CPU0 queue. The distinguishing input is a
secondary-CPU `call_rcu` through `state.rcu()`: correct ownership leaves CPU0
empty and places the entry on CPU1. The pre-fix disposable-archive regression
fails with CPU0 length `1` instead of `0` (`before.log.gz` in
`docs/evidence/smp-locking/percpu-rcu-queue-20261229/`).

The representation retains `rcu` as the CPU0 queue for existing fixtures and
adds `rcu_secondary` for possible CPUs 1 through 3. `rcu_for_cpu` and
`rcu_for_cpu_ref` provide checked access, while `SlabFreeState::rcu` selects
`current_cpu`. Production enqueue, validation, and dispatch paths use that
selection. The shared slow-free path takes a guarded snapshot of the execution
CPU and projects the matching queue; `kmem_cache_free_on_cpu` passes its
explicit CPU through instead of silently using CPU0.

## Barrier ordering

A per-CPU barrier that drains only the caller's queue leaves callbacks on other
CPUs pending. `rcu_barrier` therefore iterates every possible CPU and dispatches
each queue in its owning `with_cpu` context. The flush regression has one
handoff on CPU0 and one on CPU1, boots CPU1's RCU context explicitly, and checks
that all queues are empty and both callbacks are counted. It does not implicitly
online a CPU or hide an unavailable-CPU error.

Inline offline migration follows the pinned order: entrain the barrier token
before merging and empty the outgoing queue only after a successful transfer.
Linked continuations now use the complete migration representation in
`docs/design/offline-linked-migration.md`; fixed-capacity and unrepresentable
orders still fail loudly rather than dropping callbacks.  The kernel RCU
barrier helper/state is implemented there too, while the full blocking driver
and live offline transition remain open in `docs/design/cpuhp-boot-state.md`.

## Verification

- Pre-fix counterexample: CPU0 queue length `1` instead of `0` (`before.log.gz`).
- Focused RCU and flush targets: 44 passed (`focused-after.log.gz`).
- Complete SLUB suite: 343 passed in debug and 343 passed in release
  (`slub-debug.log.gz`, `slub-release.log.gz`).
- Staged workspace gate: 2,067 passed (`workspace-debug.log.gz`).
- Payload build/`xtask verify` and the pinned QEMU matrix pass 20/20 (four
  regular-boot metadata conditions skipped); image SHA-256 is
  `825e360c8a78dbcbce4e1f962ad1ec590d593c19f4bd6dbaa5e949c04366fc39`.
  Evidence: `docs/evidence/smp-locking/qemu-percpu-rcu-queue-20261229/`.
- Clippy and formatting checks pass.

No focused or full SLUB SMP Miri result is claimed for this snapshot.
