# SLUB cache geometry error-path repair

## Finding

`create_cache` called `panic!` whenever `calculate_sizes` returned zero,
regardless of `SLAB_PANIC`. The pinned `__kmem_cache_create_args` returns an
error for ordinary callers and panics only for `SLAB_PANIC`; the old Rust path
also printed the positive errno `22` instead of the pinned `-EINVAL` (`-22`).
The failing input is a 5 MiB object with the reference order configuration,
which makes `calculate_order` fail after descriptor allocation.

## Repair

- Added `SlabError::InvalidCacheGeometry` for the pinned `-EINVAL` result.
- `create_cache` now calls the existing `rollback_creation` path before
  returning, so the descriptor and registry entry allocated before geometry
  evaluation are released rather than leaked.
- Ordinary callers receive `InvalidCacheGeometry`; `SLAB_PANIC` retains the
  panic path with `Reason -22`. Cleanup errors remain visible instead of being
  hidden by the original geometry error.

## Evidence

- `geometry-before.log`: the new non-panic regression failed before the fix,
  showing the unconditional panic and `Reason 22`.
- `geometry-focused.log`: both regressions pass after the repair. The
  non-panic case returns `InvalidCacheGeometry` and preserves the registry
  length; the `SLAB_PANIC` case panics with `Reason -22` after rollback.
- The complete SLUB suite and complete per-CPU suite pass, and SLUB Clippy
  passes.
- Debug job `3b7b3d0deaba`: exit `0`, 442 result lines, 2759 passed, 0 failed,
  0 ignored. Raw log: `workspace-debug.log.gz`.
- Release job `0dc9a63280be`: exit `0`, 442 result lines, 2759 passed, 0 failed,
  0 ignored. Raw log: `workspace-release.log`. Normalized target multisets and
  result sequences match debug exactly (442 entries, 423 unique targets).
- Both logs embed the four-entry incremental snapshot
  `88b77c1ca23d477e5cdf5158cdd876c3c7cbb128d0208adcec58735337722630`;
  `source-index.txt` matches the current staged index and there are no unstaged
  Rust/tool/test changes.
- Payload build job `25ebd851c67a` exited `0`; see `payload-build.log` and
  `dist/build-record-slub-geometry-error-path-20270102.json`. Image SHA-256:
  `a2f6bca193d05a04b864388bcfed906a4e9fd7644d171c57492d134de7ae606b`.
  Uncompressed payload SHA-256: `69710ecf6e89c38d34dd7e5882db8abc8aa24c4ef991d7635cee33835a3fb924`.
  All build-record component hashes and sizes match, and the build log records
  a byte-exact image round-trip.
- Image verification job `864f628a951f` exited `0`; see `payload-verify.log`.
  The immutable matrix input is `/tmp/opencode/slub-geometry-image-a2f6bca1.bin`.
- Full matrix job `35aa61bb4f17` is running on that immutable image. No matrix
  result is claimed yet. The earlier E820 image and matrix are historical for
  this source change. Full SMP/RCU/scheduler behavior, NPROC geometry, and
  other subsystem obligations remain open.

## Review follow-up

The final review found that the geometry panic must be handled at the
`__kmem_cache_create_args` consumer boundary with the pinned message
`__kmem_cache_create_args: Failed to create slab '<name>'. Error -22`, rather
than the boot-cache `Creation of slab ... Reason ...` form. The current image
is therefore not final; the consumer error path and exact-message regression
will be corrected and all affected gates rerun before commit.
