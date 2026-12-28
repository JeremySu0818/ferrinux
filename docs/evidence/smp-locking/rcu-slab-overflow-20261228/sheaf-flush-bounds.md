# Sheaf flush size bounds — 2026-12-28

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Counterexamples and correction

The pin's flush callers do not impose a cache-capacity check. An initial Rust
validator incorrectly added `size > cache_capacity -> InvalidInuse`; failed
workspace job `55b5a9394f50` then produced six `InvalidInuse(..., 0)` failures
in RCU fixtures whose caches have capacity zero but valid manually allocated
sheaves. That failed log and job record are preserved in
`workspace-flush-bounds-20261228-failed.tar.gz`; the gate remains unverified.

The final validator checks only the fixed model array bound, `size <= SHEAF_CAP`,
before any flush buffer access or size reduction. It does not reject valid
capacity-zero RCU/bootstrap states. Earlier `sheaf-flush-repro.patch`,
`sheaf-flush-final-repro.patch`, and `sheaf-flush-size-before.log.gz` are
retained as superseded experiment records; `sheaf-trylock-first-repro.patch`
contains the final regressions.

The original oversized cases were:

- `size = 65` with a 64-object buffer: `sheaf_flush_unused` panicked with a
  range-end overflow (`sheaf-flush-unused-before.log.gz`).
- `size = 65` in `__sheaf_flush_main_batch`: the old code reduced the size and
  then panicked on the object slice (`sheaf-flush-main-before.log.gz`).
- The same invalid size through `sheaf_try_flush_main` left the per-CPU lock
  held after the batch error.
- Prevalidating before `sheaf_try_flush_main` also changed lock-contention
  semantics: it returned `SheafCapacityTooLarge(65)` instead of `Ok(false)`
  (`sheaf-trylock-contended-before.log.gz`).

## Implementation and regression

`validate_sheaf_flush_size(size)` checks only `SHEAF_CAP`. `main_flush_geometry`
resolves and validates the current main sheaf for the batch. `finish_flush_batch`
is used by `sheaf_flush_main` and `sheaf_try_flush_main` after the batch: if an
error occurred before the normal unlock, it releases the current CPU's lock;
if the batch already unlocked, it does nothing. Thus direct batch callers keep
their explicit error-unlock requirement, while public wrappers preserve
trylock-first decline behavior and do not strand the lock on early errors.
The wrappers require exclusive `&mut SlubState`, so no other owner can acquire
between a batch error and `finish_flush_batch`; the held check therefore
performs exactly one cleanup unlock. An unlock failure remains fail-loud and
does not trigger a second unlock.

The final regressions are `sheaf_flush_rejects_excess_buffer`,
`sheaf_flush_main_rejects_excess_buffer`, `sheaf_try_flush_error_releases_lock`,
`sheaf_try_flush_contended_declines_before_validation`,
`main_flush_post_commit_error_preserves_remainder`,
`main_flush_post_cas_list_error_preserves_commit`,
`main_flush_error_preserves_prefix_and_remainder`, and
`main_flush_error_preserves_original_order`. They check unchanged invalid
sizes, lock state, pinned contention results, and commit-aware remainder
restoration. `main_flush_rejects_invalid_object_before_commit`
verifies that an invalid address is rejected before any size reduction or group
commit, leaving all objects and both slab inuse counts unchanged. The
remainder-aware path also restores only uncommitted objects after a later
group fails; the post-commit underflow regression verifies that A stays freed
while B's object is restored. The live post-CAS list-corruption regression
removes B from the partial list but leaves it marked partial, so the second
group fails after its freelist CAS; A and B remain committed and the main
sheaf retains no restored objects. The original scratch patch and log are
`main-flush-post-cas-list-repro.patch` and `main-flush-post-cas-list.log.gz`;
the promoted debug/release run is `sheaf-post-cas-live-20261228.log.gz`.

A second audit found two restoration boundaries not covered by that case. With
a 33-object sheaf, the tail batch leaves an untouched prefix; the old error
path overwrote it and reported only the restored batch count. With original
batch `[A0, B, A1]`, the grouped builder's compaction swap reordered the
uncommitted objects before a pre-CAS underflow. The scratch failures are
`main-flush-prefix-before.log.gz` and `main-flush-order-before.log.gz`; the
combined repro is `main-flush-prefix-order-repro.patch.gz`. The restoration helper
now keeps a pristine batch copy, matches uncommitted identities with
multiplicity, and writes them after the untouched prefix in original order.
Both regressions and the affected debug/release targets pass in
`main-flush-prefix-order-live.log.gz`.

The sibling `sheaf_flush_unused` path had a post-CAS variant of the same
ownership bug: after A committed and B reached its freelist CAS, a later
partial-list error left committed B queued for a double free. The pre-CAS
underflow control remains passing; the post-CAS failure is preserved in
`sheaf-flush-unused-post-cas-before.log.gz`, with the correction in
`sheaf-flush-unused-post-cas-repro.patch.gz`. Both flush families now share
`restore_uncommitted_objects` and the remainder-aware bulk operation. The live
`sheaf_flush_unused_error_preserves_remainder` and
`sheaf_flush_unused_post_cas_error_preserves_commit` regressions pass in
`sheaf-flush-unused-retry-live.log.gz`, including repair and retry without a
second free, with `sheaf_tests` 47/47 in the latest affected run.

Invalid later addresses also required preflight before any group commits. The
unused-sheaf and public bulk fixtures are `sheaf_flush_unused_rejects_invalid_object_before_commit`
and `kmem_cache_free_bulk_rejects_invalid_object_before_commit`; their failing
traces are `sheaf-flush-unused-invalid-before.log.gz` and
`public-bulk-invalid-before.log.gz`, and the correction is
`bulk-preflight-repro.patch.gz`. Preflight now covers the main batch, unused
flush, internal detached loop, and public bulk entry. The passing live run is
`bulk-preflight-live.log.gz`.

The earlier RCU-overflow expectation was corrected because a full inline queue
extends a slab-owned continuation. Additional post-commit failure-injection
cases remain open in `docs/inventory/obligations/live-2092-main-batch-post-commit.md`.
The earlier scratch post-unlock case is superseded by preflight and retained
only as historical evidence; its patch and logs are
`sheaf-after-unlock-repro.patch`, `sheaf-after-unlock-mutant.log.gz`, and
`sheaf-after-unlock-after.log.gz`. The earlier fixed raw log is
`remainder-live-native.log.gz`, with contention logs
`sheaf-trylock-contended-before.log.gz` and
`sheaf-trylock-contended-after.log.gz`. RCU tests pass 13/13 in debug and
release. Workspace job `10c68acd3d04` passed 1,911 tests with an exact staged
input match, and live native job `9bea235d2abb` passed 299 tests in each profile
on the current bulk-preflight snapshot. Earlier workspace, native, and Miri
records are historical. Release workspace, full current Miri plus `free_tests`,
payload, and QEMU receipts for this snapshot remain required.
