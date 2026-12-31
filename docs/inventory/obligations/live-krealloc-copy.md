# Krealloc replacement cleanup

Status: partially addressed in the combined recovery candidate on `35b9db26`;
live promotion and the remaining ownership cases stay open. The 2026-12-31
large-growth increment is recorded in
`docs/evidence/allocator-krealloc-large-20261231/`. This is not a claimed Linux
differential. The earlier unmodified `kmalloc_api_tests` baseline passes 6/6;
see `docs/evidence/allocator-recovery-20261228/krealloc-api-tests.log.gz`.

Pinned `krealloc_node_align_noprof` allocates a replacement, copies with an
infallible `memcpy`, and frees the old object only when the replacement is
non-null and distinct (`mm/slub.c:7034-7058`). The original Rust implementation
used fallible `copy_backing` after `kmalloc` succeeds; on its unfixed error path
it returned without releasing the new allocation. The old object remained
allocated, but the replacement was leaked. The current bounded increment keeps
replacement cleanup and extends it to large endpoints.

Required cases before closure:

1. Valid slab growth copies the old bytes, frees the old object exactly once,
   and returns the replacement.
2. Replacement allocation failure preserves the old object and returns `None`.
3. A model-only copy failure frees the replacement exactly once, preserves the
   old object and its bytes, and leaves no new slab or large-allocation record.
   Cleanup must resolve the replacement's cache through `virt_to_slab` and
   `slabmem::cache_id` (or the large-allocation branch) and preserve the original
   copy error if cleanup succeeds.
4. Failure of the old-object free after a successful copy has explicit ownership
   for both objects and a retry path; do not double-free or lose either identity.
5. Large-object growth uses checked backing copies and releases the old range;
   the 2026-12-31 increment covers its success and copy-failure cases.

The repair must preserve the existing public result type and old-object ownership
on every error, with a real `kmalloc_api` caller and failure-injection evidence.

## Scratch repair and remaining boundaries

After a replacement copy fails, the candidate resolves the replacement through
`virt_to_slab` and `slabmem::cache_id`, or through the large-allocation branch,
and frees only that replacement. The original copy error is returned when
cleanup succeeds. Both cleanup and the later old-object free are guarded by
`new != p`, matching the pinned outer wrapper's distinct-replacement condition.
The zero-inuse old-slab case is rejected before replacement allocation by the
first `__slab_free` underflow preflight. `krealloc_old_free_underflow_preserves_state`
verifies the same `InuseUnderflow(0, 1)` error with the old bytes, zero inuse,
and original replacement sheaf intact; its before/after traces are
`krealloc-oldfree-before.log.gz` and `krealloc-oldfree-after.log.gz` in the
recovery-candidate evidence directory. This is a Rust model-only validity guard
for an impossible allocated-object state, not a new Linux ABI rule; valid pinned
callers cannot present a zero-inuse old allocation.

The separate `krealloc_replacement_allocation_failure_preserves_old` control
drains the big cache through real allocations and verifies that a failed
replacement allocation preserves the old bytes and slab inuse count. It required
no production change; its log is
`docs/evidence/allocator-recovery-20261228/recovery-candidate/krealloc-alloc-failure.log.gz`.

`krealloc_copy_failure_frees_replacement_and_preserves_old` and
`krealloc_large_copy_failure_frees_replacement_and_preserves_old` force the
copy error after a real sheaf/large allocation, check the exact original
`BackingOutOfRange` error and old bytes, and verify replacement ownership. The
failing base traces are
`docs/evidence/allocator-recovery-20261228/recovery-candidate/krealloc-slab-before.log.gz`
and `krealloc-large-before.log.gz`; the fixed candidate result is
`docs/evidence/allocator-recovery-20261228/live-combined-workspace.log.gz`.

Still open:

- A later failure of the old-object free after a successful copy still needs an
  explicit two-object ownership and retry design; the zero-inuse preflight does
  not cover post-preflight or post-commit failures, and the candidate does not
  claim to rollback those transitions. In particular, `free_to_pcs` can fail after
  `__pcs_replace_full_main` has transferred state, so freeing the replacement on
  that error is not a proven safe rollback. A repair must make the old-free
  transition transactional or preflight it and preserve both identities.
- If replacement cleanup itself fails, the original copy error and the new
  object's retry identity need a dual-error contract. The current `?` path is
  loud but does not prove that contract.
- The same-address guard is source-derived; no valid allocator producer for
  `new == p` was found, so it remains an unexercised defensive branch.
- The 2026-12-31 increment replaces the former `KreallocLargeGrow` boundary
  with checked large-endpoint copies and shared owner release. Its success and
  copy-failure charge observations are in
  `docs/evidence/allocator-krealloc-large-20261231/`; the original `large` row
  remains open for the live-caller and ownership cases above.

## Post-copy old-free audit — 2026-12-31

The large-growth repair did not make the old-free transition transactional.
The audit found three independent blockers:

- `free_to_pcs` can call `__pcs_replace_full_main`, which unlocks, flushes,
  installs a replacement sheaf, and can fail after those transfers
  (`rust/mm/slub/src/free.rs:527-654`). A later error therefore cannot be
  handled by blindly freeing the new `krealloc` replacement: the old object's
  state and the replacement's owner may both have changed.
- Large free uses `free_frozen_pages` before removing its range and charge
  (`rust/mm/slub/src/large.rs:43-51`). The read-only preflight covers prepare
  extents and selected PCP entries, but explicitly leaves later intrusive
  buddy-list recovery open (`rust/mm/page_alloc/src/objfree.rs:1733-1747`);
  replacement allocation can also change the PCP state before old free.
- After a successful copy, `krealloc` calls `free_replacement(...old...)?`
  while `new` is only a local value (`rust/mm/slub/src/kmalloc_api.rs:213-219`).
  The current `Result<Option<u64>, SlabError>` has no replacement identity on
  an old-free error, so callers cannot retry or release both objects without
  an explicit error payload or a transactional result design.

Required next work is a two-object commit/ownership design: either preflight
the complete old-free transition, including all resource changes, or define
an error/retry contract that preserves both identities and every partial
transfer. Inject failures after each transfer, after replacement cleanup
failure, and on retry/reuse. Until then, keep the original old-free and
dual-error gates open; do not suppress the error or claim rollback.

## Allocation zeroing increment — 2026-12-30 (scratch)

The scratch candidate now clears the complete slab `object_size` and large
order span for public zalloc paths, and clears the spare tail of preserved
`krealloc` objects when `__GFP_ZERO` is present. The new backing helper
preflights the entire range before writing. Tracked allocation ownership is
used for cleanup after a failed public allocation zeroing; the wrapper uses
the same atomic helper. Short-window tests check the original error, unchanged
bytes and accounting after cleanup, and retry after repair. Source-derived
counterexamples and the debug/release/workspace results are recorded in
`docs/evidence/kmalloc-zeroing-20261230/README.md`.

This increment does not close the `large` row. Large-object growth now uses
checked backing copies and shared owner release; old-object free, dual-error
ownership, and the missing real caller remain open as above. The low-level
`slab_alloc_node` still records the zeroing decision while
the production zalloc wrappers perform backing writes, so direct external
callers supplying `__GFP_ZERO` outside those wrappers remain an audit item.
The in-tree `desc_zalloc` caller is covered by
`docs/evidence/desc-zalloc-zeroing-20261230/`; other direct callers remain
subject to that audit. No Miri, payload, QEMU, or full-rewrite closure is
claimed.
