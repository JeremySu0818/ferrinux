# Linked offline RCU callback migration

Status: slab-owned linked continuation transfer, stable whole-`RcuData` access,
and serialized offline/barrier model operations are implemented and verified.
This is not complete general RCU or live-hotplug closure.

## Counterexample and ownership

Pinned `rcutree_migrate_callbacks` entrains `rcu_barrier_entrain` before
`rcu_segcblist_merge`, then disables the outgoing list only after the complete
merge (`kernel/rcu/tree.c:4523-4571`).  The SLUB model previously rejected every
queue with a slab-owned continuation using `RcuMigrationLinked`.

The pre-fix regression fills CPU1's inline queue and defers a real slab behind
it.  Migration returns `RcuMigrationLinked` before the fix
(`docs/evidence/smp-locking/offline-linked-migration-20261229/before.log.gz`).
The fixed operation transfers the slab and its callback exactly once, preserves
the done/pending split, and appends the barrier token behind the complete chain.

## Transfer representation and order

The safe SLUB queue retains its inline FIFO and slab metadata links.  Barrier
heads which cannot remain inline use indexed `RcuBarrierNode` records owned by
`SlubState`; these are safe handles, not raw pointers or a new Linux ABI.  The
node tag and `RCU_BARRIER_CAP = NR_POSSIBLE_CPUS * RCU_QUEUE_CAP` are explicit
model resource encodings/bounds, not constants from Linux.  Exhaustion and an
unrepresentable callback order fail with `RcuQueueOverflow` before mutation.

`migrate_rcu_callbacks` uses two private scratch FIFOs to make the pinned order
explicit: source-done callbacks, the old destination callbacks, then
source-pending callbacks and the entrained token.  Original stamps travel with
the callbacks.  The destination retains its grace-period state and receives a
wrap-safe `not_before` floor after the complete transfer.  The source is empty
only after every callback has moved.

All chain, inline-slab, duplicate-slab, representation, barrier-resource, and
stamp-floor checks precede the transfer.  A rejected preflight removes the just
entrained token and restores the original chain.  The transfer assertions are
invariant checks, not a fallback for an expected error.

For a barrier with several offline sources, `preflight_barrier_migrations`
builds a read-only rope of original queue ranges and concat nodes.  It checks
each source-done scratch, old destination scratch, and resulting destination
before any queue changes.  The rope depth and node count are bounded by the
possible-CPU count; it is not another callback store.

The original inline-only aggregate `RcuQueueOverflow` behavior is retained for
queues which do not already own a linked continuation.  Sheaf callbacks retain
the existing inline ownership rule: a transfer which would require a sheaf
beyond that inline bound is rejected rather than reordered or dropped.  This
is a bounded-model limitation, not a claim of complete general RCU queue
closure.

## Kernel barrier state

`rust/kernel/rcu` now represents `RcuData::barrier_seq_snap`,
`RcuData::barrier_head`, and `RcuState::barrier_sequence`.  The singleton atomic
count/completion records let the real stored `rcu_barrier_callback` run without
aliasing a `&mut Machine`.  `rcu_barrier_entrain` implements the pinned sequence
guard, empty-list behavior, callback insertion, count increment, and snapshot
publication.  Sequence start/end, initial-count removal, early exit, callback
marking, completion, and a subsequent barrier are covered by
`rust/kernel/rcu/tests/barrier_tests.rs`.

The serialized model `rcu_barrier` driver and RCU dead-CPU transition are
implemented and covered by host/Miri regressions. Integration with live CPU
hotplug remains open. The SLUB queue model and the kernel RCU callback-list
model are still separate implementations; this unit does not claim that they
have been unified or that the serialized model proves live SMP behavior.

## Verification

- Pre-fix linked regression: `RcuMigrationLinked` (`before.log.gz`).
- Focused SLUB RCU target: 27 passed (`focused-final.log.gz`).
- Complete SLUB suite: 352 passed in debug and release (`slub-debug.log.gz`,
  `slub-release.log.gz`).
- Complete RCU suite: 50 passed in debug and release (`rcu-debug.log.gz`,
  `rcu-release.log.gz`).
- Staged workspace gate: 2,079 passed (`workspace-debug.log.gz`).  Four
  warnings are pre-existing in `drivers-i2c` and `memblock`.
- Clippy and formatting checks pass for both touched crates.
- Payload build/`xtask verify` and QEMU pass 20/20; all eight boots passed on
  the first attempt. Image SHA-256:
  `ceb26a1d42c47192754faa603024bcbd9ddb0b61e2ed5da1473395c19ade9d2c`.
  Evidence: `docs/evidence/smp-locking/qemu-offline-linked-migration-20261229/`.

The full 149-test SLUB SMP Miri group remains unverified.  The latest observed
memory was 13,077 MiB available, below the 13,312 MiB full-group admission
threshold.  Live SMP/IRQ/hotplug, registry/pool, and the other rewrite
obligations remain open.

## Whole-`RcuData` access and serialized driver — 2026-12-30

`RcuDataCell` provides stable `UnsafeCell<RcuData>` storage and `RcuDataRef`
provides guard-scoped handles with documented unsafe invariants. Embedded
`barrier_head` links are derived from the cell's raw storage pointer, and
cross-CPU list surgery uses cell-derived list pointers; no indexed callback pool
or exposed-provenance escape is introduced. The existing callback layouts and
intrusive pointer semantics are preserved.

The serialized driver covers offline/dead-transition, migration, empty and
pending barriers, blocked-reader retry, and an offline source CPU. The exact
candidate passed the official staged workspace gate (2094), focused Miri (43),
and a separate layout Miri target (1). The prior full callback-list Miri target
passed 12/12; its layout assertions were moved to a separate target. See
`docs/evidence/smp-locking/rcu-whole-access-20261230/` for logs and limits. Live
hotplug and the full 149-test SLUB SMP Miri group remain open.
