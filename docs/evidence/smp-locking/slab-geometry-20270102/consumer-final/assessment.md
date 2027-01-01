# Final SLUB consumer error-path candidate

## Correction

The geometry failure now returns `SlabError::InvalidCacheGeometry` only after
`rollback_creation` releases the descriptor allocated before `calculate_sizes`.
The `SLAB_PANIC` decision is made at the `__kmem_cache_create_args` consumer
boundary, with the pinned message
`__kmem_cache_create_args: Failed to create slab '<name>'. Error -22`.
Ordinary callers receive the error without a panic. Cleanup errors remain
visible instead of being hidden by the original geometry error.

## Evidence

- `geometry-focused-pre-consumer.log` preserves the earlier candidate's
  regression output. `geometry-focused.log` shows both final regressions
  passing, including the exact consumer message and unchanged registry length.
- The complete SLUB suite and complete per-CPU suite pass, and SLUB Clippy
  passes.
- Debug job `c9ba34332d66` exited `0`: 442 result lines, 2759 passed, 0 failed,
  0 ignored. Raw log: `workspace-debug.log.gz` (decompressed SHA-256
  `489a38536ec78d5604dec531f90bde5c10801ead82c253011c5821630eb00fab`).
- Release job `c5dd5d79c2ff` exited `0`: 442 result lines, 2759 passed, 0 failed,
  0 ignored. Raw log: `workspace-release.log` (SHA-256
  `4ca3a34f62d76c0392f1e2deec70cb2a3cde896e66a997ad39cf9a87d9dd71bf`).
  Normalized target multisets and result sequences match debug exactly (442
  entries, 423 unique targets). Both logs embed snapshot
  `2bd485a9e93ff5011953f06362c9016eb4c47163c06c73c18c95f52533554ab1`.
- Payload build job `a2cc4fd2c3bd` exited `0`; its build record and component
  hashes match. Image verification job `8cce3bae0695` exited `0` on immutable
  image `2a205328eaf5f95253e767ea471c2577bf57df6db9f3a252279363fa6abee5ea`
  (payload `1387a8b328d579bbcb106d6986efddcaf2f730a0218e6fe37f9cb071020add12`).
- Fresh full matrix job `357173c01ee3` exited `0`: 20/20 comparisons are
  `DIFF-PASS`, with all eight boots completing on attempt 1. `matrix-final/`
  preserves every raw log, metadata file, runner receipt, attempt ledger, and
  comparison. `matrix-final/audit.log` independently replays all 20 comparisons
  byte-for-byte and verifies image/source identity. The source snapshot is
  `2bd485a9e93ff5011953f06362c9016eb4c47163c06c73c18c95f52533554ab1`.
- The earlier image and its failed matrix remain record-only. Full SMP/RCU/
  scheduler behavior, NPROC geometry, legacy IO producers, and other subsystem
  obligations remain open; this matrix does not close the `smp` recheck.
  Other cache-creation error variants and their consumer diagnostics are outside
  this geometry unit and are not claimed closed.
