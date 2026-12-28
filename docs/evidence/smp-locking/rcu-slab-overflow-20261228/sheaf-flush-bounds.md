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

The final regressions are `sheaf_flush_rejects_excess_buffer`,
`sheaf_flush_main_rejects_excess_buffer`, `sheaf_try_flush_error_releases_lock`,
and `sheaf_try_flush_contended_declines_before_validation`. They check unchanged
invalid sizes, lock state, and the pinned contention result. A scratch post-unlock
error case also preserves the original `SlabNotFound` without a second unlock;
an unconditional-unlock mutant instead returns `LocalUnlockUnheld`. Its patch and
logs are `sheaf-after-unlock-repro.patch`, `sheaf-after-unlock-mutant.log.gz`, and
`sheaf-after-unlock-after.log.gz`; it remains scratch-only coverage. The fixed raw logs
are `sheaf-trylock-first-live-native.log.gz` and
`sheaf-trylock-contended-after.log.gz`. RCU tests pass 13/13 in debug and
release. Fresh trylock-first workspace job `ac7377cf2a30` passed 1,902 tests
with an exact staged-input match; workspace job `6a7068144f1f` covers only the
earlier prevalidation version. Full native crate, release workspace, Miri,
payload, and QEMU receipts for the new Rust snapshot remain required.
