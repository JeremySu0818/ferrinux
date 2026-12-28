# Allocator recovery counterexamples — 2026-12-28

These logs are Rust failure-injection probes from detached scratch worktrees
based on `03bff86162bad2da25ba136a8f58ee4062a314d0`. They are not pinned-Linux
differential results. Each probe adds only its regression fixture to the
unmodified implementation; the failing assertion is the ownership observation.

- `vma-split-before.log.gz`: a one-object VMA pool makes right-record
  allocation fail. The original left VMA is truncated (`vm_end` 20480 to
  12288) before the error is returned.
- `vma-split-miri.log.gz`: the same one-object allocation-failure regression
  passes under Miri.
- `krealloc-slab-before.log.gz`: a forced backing-copy error preserves the old
  bytes but leaves the replacement out of its per-CPU sheaf.
- `krealloc-large-before.log.gz`: the same copy failure for a large replacement
  leaves a new large-allocation record (`len` 1 instead of 0).
- `krealloc-oldfree-before.log.gz`: a zero-inuse old object reaches the old-free
  underflow after a successful copy and leaks the replacement.
- `krealloc-oldfree-after.log.gz`: the new preflight rejects that state before
  replacement allocation and preserves the old object and sheaf.
- `krealloc-oldfree-miri.log.gz`: the same regression passes under Miri.
- `krealloc-alloc-failure.log.gz`: replacement-allocation failure preserves the
  old bytes and slab inuse count in the final scratch candidate.
- `pool-stale-file-before.log.gz`: successful file-table teardown returns parts
  with a live handle slot still present.
- `pool-stale-vma-before.log.gz`: successful VMA teardown likewise returns
  parts with live VMA slots.

The fixed candidate on `35b9db26bed0d1a7cae22ad01d5f021f79112889` is evaluated by
`../live-combined-workspace.log.gz` and its workspace receipt. Remaining failure
paths are tracked in
`docs/inventory/obligations/live-vma-split.md`,
`docs/inventory/obligations/live-pool-release.md`, and
`docs/inventory/obligations/live-krealloc-copy.md`.
