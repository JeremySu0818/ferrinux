# VMA split failure ownership

Status: open source audit, not a completed differential. The unmodified
`slab_mm_tests` baseline passes 8/8; see
`docs/evidence/allocator-recovery-20261228/vma-slab-mm-tests.log.gz`.

Pinned `__split_vma` (`mm/vma.c:553-637`) duplicates and preallocates the new
VMA, policy, and iterator before changing the original at `:612-617`. Failure
before `vma_complete` frees the new allocation and leaves the original VMA
unchanged. Rust `SlabMmStruct::split_vma` instead calls `set(idx, ...)` to shorten
the left record and then calls the fallible `insert(right)` without checking the
`set` result (or rolling back the left record).

Required cases:

1. A left-record write failure returns an error with the original VMA, slot
   order, map count, and backing object unchanged; no right VMA is inserted.
2. A right-allocation or right-record write failure restores the original left
   VMA exactly, including `vm_end`, `vm_pgoff`, and accounting, and releases any
   temporary right object exactly once. The existing `insert` error path also
   ignores a failed `pool.free`; that cleanup failure must not leak the temporary
   object or hide the original write error.
3. Successful split preserves sorted order, the right VMA's start/pgoff and
   flags, map count, and pool recycling; repeated split/teardown does not
   double-free.
4. Capacity and invalid-address failures retain the original VMA and do not
   consume a pool object. Use a one-object pool cache to force the right
   allocation to fail after the left `set`, proving that the original left VMA
   and all slots are restored rather than left truncated.
5. Compare the failure transition and final observations against the pinned
   `__split_vma` path through a real `VmaStore` consumer, not only a helper.

Do not silently ignore `set` failure or leave a truncated left VMA after a failed
right insertion. The repair must preserve the existing `VmaStore` interface and
old-record ownership on every error. A compatible implementation can allocate
and write the right record before modifying the left record, then free that
temporary right object if the left write fails; the ordinary `insert` path must
also check its cleanup free instead of discarding the error.
