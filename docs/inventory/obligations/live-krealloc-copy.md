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

## Bounded ownership record — 2027-01-01

The working candidate adds a model-only `KreallocPending` record to `SlubState`.
It retains the old and replacement addresses, the original error, the cleanup
error, and whether a free was entered. `pending_krealloc` inspects the record;
`take_pending_krealloc` transfers it to an explicit recovery caller without
changing allocator state. The public `krealloc` result type is unchanged.

`preflight_kfree` now checks the known slab and large free preconditions before
replacement allocation and again after the copy. A cleanup preflight failure can
be repaired and retried through the same public call; successful cleanup returns
the original copy or old-free-preflight error. If a free was actually entered
and failed, the record enters `OldFreeStarted` or `Cleanup { started: true }` and
a blind retry returns `SlabError::KreallocPending(old, replacement)`. The caller
must use the explicit take/recovery boundary rather than risking a double free.
The new regressions cover cleanup preflight retry/reuse, an entered old-free
failure, an entered cleanup failure with both errors, and large-old-free
preflight rejection followed by successful growth after repair.

Verification is recorded in
`docs/evidence/allocator-krealloc-ownership-20270101/README.md`: 22 focused and
410 SLUB tests pass in debug and release, the 2,628-test debug and release
workspace gates pass, build job `f73b5909dd37` and image verification pass, and
Q35 job `d04bc98e677a` passes **20/20** on image `6804cef5…`. The matrix used
attempt 2 for `reg256`, `flag256`, and `flag2048` after one PIT retry each; all
other boots used attempt 1. These are model and boot-matrix results, not a live
Linux differential or closure of the gates below.

Still open:

- The preflight is not a proof that every later sheaf, freelist, RCU, PCP, or
  intrusive buddy transition is atomic. An entered free can have partial effects;
  the pending record preserves identities but does not claim rollback or an
  automatic retry. Complete post-commit recovery remains a separate allocator
  transaction problem.
- The same-address guard is source-derived; no valid allocator producer for
  `new == p` was found, so it remains an unexercised defensive branch.
- No production `krealloc` caller was found in the Rust tree. The new tests use
  the real public API and allocator fixtures, not a live Linux differential.
- The 2026-12-31 increment replaces the former `KreallocLargeGrow` boundary
  with checked large-endpoint copies and shared owner release. Its success and
  copy-failure charge observations are in
  `docs/evidence/allocator-krealloc-large-20261231/`; the original `large` row
  remains open for the live-caller and post-commit ownership cases above.

## Required post-commit failure matrix

The bounded record does not close these cases. Each needs a real allocator
producer, an observation immediately after the named transfer, and an explicit
recovery or retry observation:

- old-free failure after `__pcs_replace_full_main` detaches or flushes a spare,
  installs a replacement sheaf, or re-enters the cache's own allocation path;
- old-free failure after the slab freelist/inuse CAS commits, after partial-list
  removal or addition, and during immediate or deferred slab discard;
- large-free failure after PCP insertion, during a PCP drain, and during
  intrusive buddy deletion/merge/reinsertion;
- replacement-cleanup failure after a sheaf push and after a large buddy return,
  including preservation of the original copy error and both identities.

For every case, retry only the operation proved not to have committed. If the
transfer is uncertain, use `take_pending_krealloc` for explicit recovery and do
not blindly free either address. Reuse the repaired old and replacement objects
through the real allocator path before considering the case closed.

## Post-copy old-free audit — 2026-12-31 (historical)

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
- At that audit, after a successful copy, `krealloc` called
  `free_replacement(...old...)?` while `new` was only a local value. The
  `Result<Option<u64>, SlabError>` then had no replacement identity on an
  old-free error, so callers could not retry or release both objects without
  an explicit error payload or a transactional result design.

The bounded record above addresses identity retention and explicit recovery,
but it does not prove that every partial transfer is retryable. Complete
post-commit recovery still requires a two-object commit/ownership design:
either preflight the complete old-free transition, including all resource
changes, or define an error/retry contract that preserves both identities and
every partial transfer. Inject failures after each transfer, after replacement
cleanup failure, and on retry/reuse. Until then, keep the original old-free and
dual-error gates open; do not suppress the error or claim rollback.

The 2027-01-01 terminal map-change final-list preflight in
`docs/evidence/pool-map-change-final-preflight-20270101/` covers one buddy
failure leg for single-chunk releases. The following cross-list increment in
`docs/evidence/pool-cross-list-preflight-20270101/` validates neighbor identity
before mutation. Neither closes the large-free post-commit matrix above:
nonterminal/multi-chunk map changes, dynamic intrusive-list recovery,
replacement cleanup, and real `krealloc` callers remain open.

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
