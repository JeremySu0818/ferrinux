# Full-main restart relock correction — 2026-12-28

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Counterexample and ownership

Pinned `__pcs_replace_full_main` (`mm/slub.c:5964-6089`) unlocks for allocation,
then relocks at `:6064` and assigns `pcs = this_cpu_ptr(...)` at `:6067`.
If the current main is still full at `:6074`, it executes `goto restart` at
`:6075`; the next iteration must therefore use that newly resolved `pcs`.

The pre-follow-up Rust code rechecked the current CPU in
`__pcs_full_main_needs_restart_after_relock`, but retained the old local
`cpu_idx`. After a migration, the restart predicate and the next iteration
could therefore inspect different per-CPU records. The owner is the current
CPU's per-cache sheaf lock and PCS record, not the captured pre-unlock index.

The distinguishing scratch interleaving starts with full mains on CPUs 0 and
1. CPU 0's main contains real objects from slab 940 and is flushed while the
replacement is unlocked. A concurrent barn producer then supplies an empty
sheaf and the context migrates to CPU 1 before the relock. CPU 1's main is
still full, so the pin restarts on CPU 1 and installs the empty sheaf there;
CPU 0's flushed main remains unchanged. The old Rust loop instead used
`cpu_idx = 0` for the next iteration and modified CPU 0.

## Implementation and regression

`__pcs_full_main_restart_after_relock` in `rust/mm/slub/src/free.rs` resolves
`state.current_cpu` into the caller's `cpu_idx` before evaluating the restart
predicate. `__pcs_replace_full_main` uses that helper after the try-flush
relock. The existing post-relock install helpers continue to resolve the
current CPU for the got-empty install paths.

The focused `full_main_restart_uses_current_cpu` regression checks both restart
outcomes and verifies that the next-iteration index becomes CPU 1. The
current-helper full-caller scratch reproducer is
`full-main-restart-current-repro.patch`; its failing log is
`full-main-restart-current-repro.log.gz` (exit 101, CPU 1 retained its old main).
The fixed scratch run is `full-main-restart-current-after.log.gz` (exit 0).
Earlier equivalent scratch records `full-main-restart-repro.*` and
`full-main-restart-after.log.gz` are retained. A disposable mutant removing
only the index update is `full-main-restart-mutant.patch`; its log fails with
`cpu_idx = 0` instead of `1`.

## Verification boundary

The live focused `free_tests` target passed 22 tests in debug and release;
native SLUB job `27503149ffc3` passed 283 tests in each profile, including
`free_tests` 22 and `sheaf_tests` 32 in each. Formatting, Clippy, and the
41-test repository harness passed. Fresh debug workspace job `bf89b6bb5359`
passed 1,895 tests with zero failed or ignored and an exact staged-input match;
its original log and archive are staged. Focused Miri job `41505e1f065b`
passed `free_tests` 22/22 with `matches_index=true` and exact test identities.
These results cover the helper and serialized fixture only. The scratch interleaving
is not live SMP proof. Fresh release workspace and the full current SLUB Miri
group plus `free_tests` (including `sheaf_tests`) are required, along with
payload and QEMU receipts, for the changed Rust snapshot; earlier receipts in
`replacement-relock.md` predate this correction. Real scheduler/IRQ execution,
CPU migration, and the prefill/Maple Tree API family remain open.
