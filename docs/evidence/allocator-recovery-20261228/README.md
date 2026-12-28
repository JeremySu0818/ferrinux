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
