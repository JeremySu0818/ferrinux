# Whole-`RcuData` access, offline barrier, and descriptor rollback — 2026-12-30

Base HEAD: `33a1efa1b04b486aeacd1fd8f5c5fecb06d4a124`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

## Implementation covered

- `RcuDataCell` is a transparent, stable `UnsafeCell<RcuData>` ownership boundary;
  `RcuDataRef` is an unsafe, copyable handle with documented stability and
  serialization preconditions. The existing `RcuData`, `RcuHead`, `RcuCblist`,
  and `SegCbList` representations and embedded callback heads are unchanged.
- GP, `call_rcu`, task-reader, xarray, and per-CPU callers use guard-scoped
  handles. Embedded barrier links are derived from the cell's raw storage
  pointer; cross-CPU splices use cell-derived list pointers. No indexed callback
  pool, exposed-provenance escape, or Miri suppression is used.
- The serialized offline/dead-transition and blocking `rcu_barrier` model now
  covers entrainment, migration, GP/callback processing, empty and pending
  barriers, blocked-reader retry, and an offline source CPU. Live hotplug
  integration remains a separate obligation.
- Descriptor insertion failure returns the allocated descriptor object through
  `kmem_cache_free`; five additional SLUB RCU regressions are included.

## Verification

- Official staged-input workspace exercise: **2094 passed, 0 failed, 0 ignored**;
  four pre-existing warnings in `drivers-i2c` and `memblock`. See
  `workspace-final.log.gz`. The earlier quota failure is retained as
  `workspace.log.gz`, and the earlier successful run as `workspace-retry.log.gz`;
  neither is the authoritative final result.
- Release affected crates: **472 passed**, no warnings (`release.log.gz`).
- `cargo fmt --check` and clippy for `rcu`, `task`, `xarray`, and `slub` pass;
  see `clippy.log.gz`.
- Exact-worktree Miri: nine focused targets, **43 passed**, plus the separate
  layout target **1 passed** (`miri-focused.log.gz`, `miri-layout.log.gz`).
  This includes barrier 3/3, offline 2/2, blocking driver 4/4, GP 20/20,
  call_rcu 7/7, boot 4/4, and three oracle targets 1/1 each.
- Prior full callback-list Miri target: **12/12 passed** in 6852.94 seconds
  (`miri-segcblist.log.gz`). The two layout assertions were moved to the separate
  `data_layout_tests.rs` target afterward; the original callback-list test file
  was restored, so the full target was not repeated.
- Combined SLUB source export: focused RCU **32/32**, init-chain **16/16**, and
  complete SLUB **358/358** in both debug and release (`rcu-focused.log.gz`,
  `init-chain.log.gz`, `slub-debug.log.gz`, `slub-release.log.gz`).

## Limits and open obligations

- The full **149-test SLUB SMP Miri group remains unlaunched**. The latest
  observed available memory was about 6.1 GiB, below the 13,312 MiB admission
  threshold; no full-group pass is claimed.
- Original jobs `4da76cf27399`, `21ce5e3556b4`, and `52890558d023` were still
  running when this evidence was written. Their raw results and input identity
  have not been ACKed here.
- The new offline/driver operations are serialized model operations, not proof
  of live SMP/IRQ/hotplug behavior. Production hotplug integration, general RCU
  concurrency, dynamic registry storage, and pool release/stale-handle gates
  remain open. Payload/QEMU was not rerun for this candidate.

See `commands.txt` and `input-identity.txt` for exact commands and source identity.
