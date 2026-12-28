# Allocator recovery audit baselines — 2026-12-28

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The following unmodified consumer suites pass on the current tree. They are
baselines for the open recovery cases, not closure evidence for those cases:

- `vma-slab-mm-tests.log.gz`: `cargo test --locked -p mmap --test slab_mm_tests`,
  8 passed, 0 failed, 0 ignored.
- `pool-slab-file-table-tests.log.gz`: `cargo test --locked -p fs-core --test
  slab_file_table_tests`, 6 passed, 0 failed, 0 ignored.
- `krealloc-api-tests.log.gz`: `cargo test --locked -p slub --test
  kmalloc_api_tests`, 6 passed, 0 failed, 0 ignored.
- `pool-tests.log.gz`: `cargo test --locked -p slub --test pool_tests`,
  2 passed, 0 failed, 0 ignored.
- `mmap-full-tests.log.gz`: `cargo test --locked -p mmap`, 35 passed across
  `boundaries`, `mmap_tests`, and `slab_mm_tests`, 0 failed, 0 ignored.
- `fs-core-full-tests.log.gz`: `cargo test --locked -p fs-core`, 186 passed
  across 58 result blocks, 0 failed, 0 ignored.
- `large-tests.log.gz`: `cargo test --locked -p slub --test large_tests`,
  5 passed, 0 failed, 0 ignored.
- `backing-tests.log.gz`: `cargo test --locked -p slub --test backing_tests`,
  4 passed, 0 failed, 0 ignored.

The associated open contracts are recorded in
`docs/inventory/obligations/live-pool-release.md`,
`docs/inventory/obligations/live-krealloc-copy.md`, and
`docs/inventory/obligations/live-vma-split.md`. Failure injection and the
required production-consumer differentials remain open.

## Recovery counterexamples and combined candidate

The failing-base VMA, `krealloc`, and stale-handle traces are indexed in
[`recovery-candidate/README.md`](recovery-candidate/README.md). The combined
lock-and-recovery workspace result is recorded in
`live-combined-workspace.log.gz`, which passed 1,942 tests at `35b9db26`; its
receipt and remaining open gates are reviewed separately from these baseline
suites.

## Consolidated candidate verification

`native-slub.log.gz` records 14 passing native SLUB tests on the consolidated
candidate: 10 `kmalloc_api_tests` and 4 `pool_tests`, with no failures or
ignores. The directional candidate also has a 1,954-test workspace pass and 46
mmap tests in debug and release. Fresh VMA and SLUB Miri runs, the full release
workspace, and the remaining C/live differential gates are still pending; these
native results are not closure evidence.
