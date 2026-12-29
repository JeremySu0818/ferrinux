# Registry creation rollback — 2026-12-30

Main base: `d0493136b38449d39dc1732b521c887c1c252130`
Scratch snapshot: `3371f0afabd509f13d98113d27294d99757739b0`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

## Implementation

- `ChargedObject` retains each allocation address and its source cache,
  including the large-kmalloc release path.
- `SlubState::creation_rollback` holds transient descriptor, node, barn, and
  registry-removal progress. It is rollback metadata, not another cache store.
- `do_kmem_cache_create_tail_transaction` wraps the existing low-level tail for
  production callers. `create_cache`, kmalloc creation, and boot initialization
  use it; the original low-level tail tests remain unchanged.
- Rollback follows the pinned order: per-CPU sheaf destruction, barn/node
  release, newest registry-entry removal, then descriptor release. Completed
  steps are cleared so cleanup retry cannot double-free them. The original
  creation error is returned after successful cleanup; cleanup errors are
  retained through `restore_error`.

## Verification

- The new pre-fix regression failed with registry length 5 instead of the
  required prior length 4 (`regression-before.log.gz`).
- Public `kmem_cache_create` failure plus successful retry passes, including
  descriptor, node, barn, and per-CPU state restoration
  (`public-entry-retry.log.gz`).
- Descriptor cleanup failure after registry removal and a successful second
  cleanup attempt passes (`cleanup-retry.log.gz`).
- Init-chain: **18 passed**. Complete SLUB: **360 passed** in debug and release.
- Official staged-input workspace exercise: **2096 passed**, 0 failed, 0
  ignored; four pre-existing warnings (`workspace-final.log.gz`). Earlier
  successful and quota-failure logs are retained as `workspace.log.gz` and
  `workspace-quota-failure.log.gz`.
- Clippy for `slub --all-targets` passes (`clippy.log.gz`).

## Limits

The fixed `CACHE_CAP` registry, dynamic storage, arbitrary cache destruction,
ID reuse, and the remaining pool/live-hotplug obligations are still open. The
full 149-test SLUB SMP Miri group was not run because available memory remained
below its admission threshold. Original focused jobs remain running and
unverified here. No payload/QEMU run or push/publication/deployment was done.
