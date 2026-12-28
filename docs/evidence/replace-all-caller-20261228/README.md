# VMA `do_munmap` caller recovery evidence — 2026-12-28

Base implementation: local commit `20a2cc28` in
`/tmp/opencode/ferrinux-replace-all-probe`.

The staged test-only follow-up adds
`do_munmap_allocation_failure_preserves_original` to
`rust/mm/mmap/tests/slab_mm_tests.rs`. A one-object pool contains the VMA
`[0x1000, 0x5000)`. The real caller `do_munmap(0x3000, 0x1000)` needs left and
right remainders, but cannot allocate the right record.

`before.log.gz` was produced by restoring only the base `slab_mm.rs` in the
disposable caller worktree: the caller returned `-ENOMEM` and the snapshot was
empty. `after.log.gz` is the fixed run: the same errno is returned and the
original VMA, slot map, and recycling path are preserved.

The full caller-probe mmap suites pass 40 tests in debug and release (6
boundaries + 21 mmap + 13 slab tests). `native-debug.log.gz`,
`native-release.log.gz`, and `clippy.log.gz` preserve those results.

The test patch is staged but uncommitted in
`/tmp/opencode/ferrinux-replace-all-caller`; its patch is also saved as
`/tmp/opencode/replace-all-caller.patch`. Its full kernel workspace and Miri
gates are pending. It is not part of commit `20a2cc28` and has not been
promoted. Post-preflight write/free and cleanup-failure ownership remain open
as recorded in the main recovery handoff.

## Multi-split boundary

This caller regression covers only a single-VMA first split. A separate
disposable two-VMA probe (`multisplit-probe.log.gz`)
returned `Ok(())` where the pinned sequence fails the second split allocation
after committing the first. Multi-split caller semantics remain unresolved and
are recorded in `docs/inventory/obligations/live-vma-split.md`.
