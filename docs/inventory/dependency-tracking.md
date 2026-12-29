# Dependency closure

This is the authoritative register of known dependency work. It covers
audited paths, not all of Linux. See [PLAN](../../PLAN.md) for the update
rule. New findings belong here. Keep long explanations and logs in linked
records. A row names a consumer and the prerequisites it needs for closure.
Use `python3 tools/tests/dependencies.py ID` to preview consumers and
`python3 tools/tests/dependencies.py --reopen ID` to invalidate that set.
Review IDs against the actual call graph. No file change detector can
infer every semantic dependency.

`recheck` means changed input or newly available integration to review first.
`work` has a feasible next operation, even inside a cycle. `wait` requires
an unresolved ID. `closed` requires all inputs closed and a repository-relative
evidence file covering integration, configuration and consumer checks.
Keep closed rows for future invalidation. A dash means no recorded input
or proof. IDs are stable. Separate prerequisites with spaces.

| ID | State | Needs | Affected path and required check | Proof |
|---|---|---|---|---|
| ctor | closed | backing | alloc_from_new_slab and sheaf refill. Remove 4096-byte scratch limit, verify constructor ordering and failure unwind before committing freelist state. | docs/evidence/ctor-scratch/README.md |
| reclaim | recheck | grace discard | RcuQueue, flush_rcu_free and sheaf callbacks. Preserve pending work and ownership on overflow, callback failure and requeue. | docs/evidence/grace-cycle/README.md |
| discard | recheck | reclaim smp | __slab_free, barn flush and shrink. Retest flagged and plain caches, failed detach, page reuse and counters through actual callers. | docs/evidence/grace-cycle/README.md |
| grace | recheck | smp task | kernel/rcu, SLUB and XArray. Replace injected progress with real quiescence and test a reader spanning enqueue. | docs/evidence/grace-cycle/README.md |
| task | recheck | smp | task_struct storage, current-task access and the per-task rcu_read_lock_nesting + rcu_read_unlock_special fields. The per-task state prerequisite of the grace row's G-2/G-3 reader machinery; establish task identity, migration-safe fields and reader nesting transitions through real callers. | docs/evidence/grace-cycle/README.md |
| smp | recheck | - | SlubState, CPU sheaves, node lists and freelist. Exercise real IRQ exclusion, lock ordering, CPU migration and atomic retries. | docs/evidence/smp-locking/rcu-slab-overflow-20261228/shared-lock-20261228/README.md |
| irq | recheck | smp reclaim | kfree_nolock and deferred_percpu_work. Connect irq_work delivery, drain object and RCU queues, test requeue and contention. | docs/evidence/irq/README.md |
| workers | recheck | smp | kernel/workqueue and delayed_vfree_work. Demonstrate queued per-CPU execution, cancellation and completion before teardown. | docs/evidence/workers-bound/README.md |
| offline | recheck | smp | CPUHP_SLUB_DEAD and slub_cpu_dead. Register lifecycle callbacks and exercise __pcs_flush_all_cpu with populated sheaves. | docs/evidence/offline-cpuhp/README.md |
| flush | recheck | workers offline discard irq | pcs_flush_all, kmem_cache_shrink and memory offline. Verify all online CPUs drain before node shrink, and dead CPUs are handled separately. | docs/evidence/flush-queue/README.md |
| backing | closed | - | Buddy and SlabTable. Replace bounded chunk and metadata pools with owned page storage. Verify mapping, fallback and release under pressure. | docs/evidence/backing-owned-pages/README.md |
| registry | recheck | backing | kmem_cache, the all-slabs/cache lists and kmem_cache_create. Replace the bounded CACHE_CAP registry array with dynamic cache storage. Verify creation, iteration, destruction and counts beyond the cap. | docs/design/registry-dynamic-storage.md |
| large | recheck | backing discard | kmalloc_large, kzalloc, kcalloc, krealloc and kfree. Verify zeroing, copy, old allocation on failure and charge reversal across size classes. | docs/inventory/obligations/live-krealloc-copy.md |
| pool | recheck | backing ctor discard | BackedObjectPool. Audit direct free_pool release, cache flags, multi-slab growth, exhaustion and reuse. | docs/inventory/obligations/live-pool-release.md |
| files | recheck | pool grace | SlabFileTable, FileStore, fd growth, dentry names and final fput. Exercise reference transfer, release and stale handles through VFS. | docs/inventory/obligations/live-pool-release.md |
| policy | recheck | files | Cred and LSM callbacks in permission, open and truncate. Integrate real credentials, ACLs, fsnotify and denial cleanup. | - |
| vmas | recheck | pool grace | SlabMmStruct and VmaStore. Replace fixed index and scratch arrays with Maple Tree semantics. Verify splits, failure, accounting and TLB effects. | docs/inventory/obligations/live-vma-split.md |
| dispatch | recheck | files policy vmas | Syscall entry, devtmpfs and process address spaces. Exercise the migrated stores from actual userspace and compare pinned outcomes. | - |

## Audit basis

- SLUB RCU callback ownership is per possible CPU, the SLUB barrier dispatches
  every possible CPU, and inline plus linked offline migration preserve
  done/pending order; see `docs/design/offline-inline-migration.md`,
  `docs/design/offline-linked-migration.md`, and the corresponding evidence
  directories. The kernel `rcu_barrier_entrain` helper/state and serialized
  offline/barrier model are implemented and Miri-tested, but live offline
  transition and hotplug integration remain open. Earlier payload build/verify
  and QEMU pass 20/20 for the two queue units
  (four metadata conditions skipped; inline migration used one bounded
  `flag2048` PIT retry); see `docs/evidence/smp-locking/qemu-percpu-rcu-queue-20261229/`
  and `docs/evidence/smp-locking/qemu-offline-inline-migration-20261229/`.
- Online RCU GP snapshots are implemented in `rust/kernel/rcu/src/gp.rs` and
  regressed in `rust/kernel/rcu/tests/boot_concurrency.rs`; see
  `docs/design/cpuhp-boot-state.md` and
  `docs/evidence/smp-locking/rcu-online-snapshots-20261229/`. This verifies the
  starting/retry snapshot transition only. The serialized offline callback
  transition and blocking barrier driver are covered by the 2026-12-30 candidate;
  live hotplug and the full SLUB SMP Miri gate remain open.
- The 2026-12-30 whole-`RcuData` candidate preserves embedded callback layouts
  with stable cell/handle access and adds serialized offline/barrier and
  descriptor-insertion rollback coverage. Official staged workspace passes 2094,
  focused Miri passes 43 plus layout 1, and combined SLUB passes 358 in both
  profiles. Evidence: `docs/evidence/smp-locking/rcu-whole-access-20261230/`.
  Live hotplug, the full 149-test SLUB SMP Miri group, dynamic registry storage,
  and pool release/stale-handle gates remain open.
- Offline GP boot snapshots are initialized in the same RCU path and checked
  to remain unchanged during starting; see
  `docs/evidence/smp-locking/rcu-offline-boot-snapshots-20261229/`. Dead
  snapshot capture and the production offline transition remain open; linked
  queue migration and the barrier helper/state are separate implemented units.
  Payload build/verify and the pinned QEMU matrix pass 20/20 (four metadata
  conditions skipped); see `docs/evidence/smp-locking/qemu-rcu-boot-snapshots-20261229/`.
- The bounded epoll creation rollback in `docs/design/epoll-creation-rollback.md`
  verifies fd/inode/dentry/file exhaustion and retry through `do_epoll_create`.
  It does not close `files`: singleton anonymous-inode/private-data representation,
  `next_ino`, payload integration, and the existing pool/grace/stale-handle gates
  remain open. Evidence is in `docs/evidence/epoll-creation-rollback-20261229/`.
- The 2026-12-28 detached-slab RCU overflow correction is recorded in
  [the focused evidence](../evidence/smp-locking/rcu-slab-overflow-20261228/README.md);
  it does not close `smp`, `discard`, or `reclaim`, and sheaf/deferred
  queue bounds remain separate recheck items.
- The post-`dec_slabs` continuation preflight and its two caller regressions are
  recorded in
  [the focused evidence](../evidence/smp-locking/rcu-slab-overflow-20261228/post-dec-deferred-preflight-20261228/summary.txt).
  They do not close `smp`, `discard`, or `reclaim`; later buddy/PCS failures,
  public bulk remainder recovery, and live concurrency remain open.
- The combined barn and immediate-free zone-preflight corrections are recorded in
  [combined evidence](../evidence/smp-locking/rcu-slab-overflow-20261228/combined-preflight-20261228/summary.txt).
  They cover invalid barn objects and charged lookups plus the zone-initialized
  last-free and shrink cases; they do not close `smp`, `discard`, `reclaim`, or
  the remaining buddy, public-bulk, payload, and live-concurrency gates.
- The zone/order preflight and deferred enqueue/shrink corrections are recorded in
  [order-preflight evidence](../evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/README.md).
  Native debug/release and the debug workspace passed for the combined candidate;
  alignment/range and PCP capacity have live native/debug-workspace evidence.
  RCU continuation promotion recovery has live native/debug-workspace evidence;
  other deferred RCU failure legs, public-bulk recovery, and live concurrency
  remain open.
- Bulk allocation now frees its fast-path prefix when the slow path returns
  `Err`; the focused regression verifies ownership, repair, and retry. This is
  separate from the unresolved public-free remainder and count-aware slow-refill
  error cases, and does not close live concurrency. Workspace job `ddb87e8d084a`
  passed 1,932 tests with matching staged identity.
- Refill-only freelist preflight rejects malformed chains before collection or
  detach without changing direct partial-collection callers. Native suites pass
  321 tests/profile; workspace job `75a7c5c0554a` passed 1,933 tests with matching
  staged identity. Other post-output recovery and live concurrency remain open.
- Public bulk entry validates all existing slab-owned RCU continuations before
  the first group. The invalid-chain regression preserves `p`, slab counters,
  slab count, and pending RCU work; native suites pass 322 tests/profile. Workspace
  job `212d3a49f41e` passed 1,934 tests with matching staged identity. Internal
  bulk and remainder-aware flush entries use the same guard; native suites pass
  322 tests/profile. Workspace job `b8ff48943a7e` passed 1,934 tests with matching
  staged identity. `free_to_pcs_bulk` also checks complete per-slab input counts
  before partitioning; its underflow regression preserves the earlier batch and
  native suites pass 323 tests/profile. Later post-builder errors and objects
  already transferred before other fallback failures remain open. Workspace job
  `0dd2f4c3d667` passed 1,935 tests with matching staged identity. The non-sheaf
  public loop applies the same count guard; its earlier-group regression passes
  and native suites pass 324 tests/profile. Later post-builder errors and objects
  already transferred before other fallback failures remain open. Workspace job
  `feadaf23db6a` passed 1,936 tests with matching staged identity.
- [Allocation and consumers](foundations.md), [locking](slub-locking-audit.md)
  and [shrink evidence](../evidence/cache-shrink/README.md). For the
  `reclaim` / `discard` cycle, sheaf callbacks can bulk-free objects,
  triggering another deferred slab release. Verify both directions.
- [Source comparison and remaining limits](../engineering/dependency-audit.md).
  [Earlier subsystem records](08-functional-obligations.md) remain in scope.
  Promote actionable dependencies as their callers are traced.
