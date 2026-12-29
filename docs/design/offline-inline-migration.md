# Inline offline RCU callback migration

Status: the inline offline queue migration and barrier-token ordering unit is
implemented and host-verified.  Linked slab continuations are covered by the
follow-up `docs/design/offline-linked-migration.md`; the kernel RCU
`rcu_barrier_entrain` helper/state is also implemented there.  Neither document
claims complete offline or live-hotplug closure.

## Counterexample and ownership

Pinned `rcutree_migrate_callbacks` entrains `rcu_barrier_entrain` before merging
the outgoing callback list and disables that list only after the merge. The Rust
model previously had per-CPU queues but no migration: an offline CPU with a
pending inline callback made `rcu_barrier` return `RcuCpuUnavailable(cpu)`.

The regression uses a real zero-length sheaf callback on offline CPU1 and an
online CPU0 queue whose completed wait lets the migrated callback drain without
implicitly bringing CPU1 online. Before the fix, the barrier fails with
`RcuCpuUnavailable(1)` (`before.log.gz` in
`docs/evidence/smp-locking/offline-inline-migration-20261229/`). After the fix,
the callback migrates, is freed exactly once, and every queue is empty.

## Merge and barrier ordering

`migrate_rcu_callbacks` preflights linked state and capacity, entrains a
`RcuKind::Barrier` token behind the source's last pending stamp, and merges the
inline source into an online destination. Done source entries precede the
destination's old entries; pending source entries and the token follow them.
The source is empty only after the complete transfer. If a later validation
fails, the just-entrained token is removed so the operation can be retried.

A `not_before` stamp floor keeps later enqueues behind the merged token. It is
unset-aware and uses the pinned wrap-safe sequence comparison; overflow at the
sequence boundary fails loudly. The token is complete when dequeued after all
preceding callbacks, which is also when `rcu_barrier` may return.

`rcu_barrier` selects an online destination, preflights every offline queue
before changing any of them, migrates offline inline queues, and then drains all
possible CPUs in their owning contexts.  The follow-up linked-migration unit
transfers slab-owned continuations and retains `RcuQueueOverflow` for an
unrepresentable bounded-model order without silent loss.  These are bounded-model
failures, not claims of pinned Linux failure behavior.

## Verification

- Pre-fix real-callback run: `RcuCpuUnavailable(1)` (`before.log.gz`).
- Focused RCU target: 21 passed (`focused-after.log.gz`).
- Complete SLUB suite: 346 passed in debug and 346 passed in release
  (`slub-debug.log.gz`, `slub-release.log.gz`).
- Staged workspace gate: 2,070 passed (`workspace-debug-final3.log.gz`).
  An earlier attempt failed in the unrelated kobject parallel test
  (`workspace-debug-final2.log.gz`); that target passed alone and the rerun
  passed.
- Payload build/`xtask verify` and QEMU pass 20/20; `flag2048` used the bounded
  PIT retry on attempt 2, and four regular-boot metadata conditions remain
  skipped. Image SHA-256:
  `ec79407dd5a820412c1074dc0bfb7eddaac3cc6aeffc765b9fd7f672125f1ddf`.
  Evidence: `docs/evidence/smp-locking/qemu-offline-inline-migration-20261229/`.
- Clippy and formatting checks pass.

No focused or full SLUB SMP Miri result is claimed for this snapshot.  The
follow-up linked continuation and kernel barrier helper work is recorded in
`docs/design/offline-linked-migration.md`; the full blocking kernel barrier
driver and live offline transition remain open in
`docs/design/cpuhp-boot-state.md`.
