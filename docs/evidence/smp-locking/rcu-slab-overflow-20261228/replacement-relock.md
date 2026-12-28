# Unlocked replacement relock corrections — 2026-12-28

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
The combined refill/relock candidate is currently uncommitted. This record
separates source-derived counterexamples from execution evidence and does not
claim live SMP closure. The later full-main restart-loop correction changes
the Rust inputs; receipts below predate that correction and are historical,
not verification of the current snapshot. See `full-main-restart-relock.md`.

## Empty-main mismatch and counterexample

Pinned `__pcs_replace_empty_main` drops the per-CPU sheaf lock at
`mm/slub.c:4768`, performs allocation/refill, reacquires it at `:4794`, and
then resolves `this_cpu_ptr` again at `:4796`. The post-relock branches at
`:4805-4829` use the current `pcs->main` and `pcs->spare`.

The old Rust operation used pre-unlock `main0` for the size check and
spare/barn updates. A scratch interleaving with pre-unlock main ID 0 and a
concurrent current main ID 1 produced main ID 3 instead of retaining current
main ID 1. The reproducer and valid failure log are
`empty-main-repro.patch` and `empty-main-repro.log`.

## Full-main CPU mismatch and counterexample

The analogous full-main path used captured `cpu_idx` after relocking at
`mm/slub.c:6067` and `:6085`, including the E2BIG install and restart guard.
A scratch case starts on CPU 0, migrates to CPU 1 during the unlock, and uses
separate charging sheaves so the nested allocation takes the fast path. The
old code leaves CPU 1 unchanged and fails the install assertion;
`full-main-repro.patch` and `full-main-repro.log` preserve that case.

## Implementation

- `install_empty_sheaf_after_relock` in `sheaf.rs` re-reads the current main
  and spare IDs and handles empty/non-empty main and absent/empty/full spare
  cases with the corresponding barn updates. The empty-main caller resolves
  `state.current_cpu` again after relocking.
- `__pcs_install_empty_sheaf_after_relock` in `free.rs` performs the full-main
  install on the current CPU. All three post-relock install sites use it.
  `__pcs_full_main_restart_after_relock` also updates the captured per-CPU
  index before evaluating the restart predicate, so the next loop iteration
  uses the freshly resolved PCS rather than the pre-migration record.
- `__slab_free` rejects zero and oversized detached-chain lengths immediately
  after cache validation, before any pair or chain access. The regressions
  `slab_free_rejects_zero_detached_chain` and
  `slab_free_rejects_oversized_detached_chain` check error identity and
  unchanged record/list state.
- `__refill_objects_node_with_flags` rejects `max_objects > p.len()` with
  `OutputBufferTooSmall` before collection, preventing an out-of-bounds write
  through the public safe slice API. `refill_rejects_short_output_buffer`
  checks the error and unchanged output/record/list state.
- `refill_sheaf` rejects `size > capacity` with `InvalidInuse` and
  `to_fill > SHEAF_CAP` with `SheafCapacityTooLarge` before subtraction or
  slicing. `refill_rejects_size_above_capacity` and
  `refill_rejects_excess_fill_capacity` check both failures and unchanged
  sheaf state.

## Regression and controls

`replace_empty_relock_rereads_current_main` covers five empty-main cases and
checks per-CPU IDs plus the exact full/empty barn owner through `take_all`.
Its fixture marks the barn allocated, as required by the live caller.
`install_empty_after_relock_uses_current_cpu` migrates to CPU 1, holds that
CPU's lock, and verifies that CPU 0 is untouched.
`full_main_restart_uses_current_cpu` checks both restart outcomes on CPU 1
while CPU 0 has a different main size and verifies the next-iteration index.
The full-caller restart interleaving and its negative control are preserved in
`full-main-restart-current-repro.patch`, `full-main-restart-current-repro.log.gz`,
`full-main-restart-current-after.log.gz`, and `full-main-restart-mutant.*`.
Earlier equivalent scratch records remain in this evidence set.

The pre-restart-follow-up candidate passed all 22 free tests and all 32 sheaf
tests, full workspace debug and release (`1895` tests each), formatting, and
Clippy. The official staged workspace gate also passed `1893` tests with exit
0: `workspace-final-combined-20261228.log.gz`. Final small Miri job
`5e7bdf622bf1` ran from that earlier snapshot. The combined pinned controls
passed: init `2583` dump lines, reclaim `25`, SMP `7`, and offline `6`, all
byte-identical. Logs are `free-tests.log.gz`, `sheaf-tests.log.gz`,
`workspace-debug.log.gz`, `workspace-release.log.gz`, and `relock-oracle-*.log.gz`
in this evidence set. These are historical receipts, not current-snapshot
verification. The restart follow-up's focused `free_tests` (22 debug and 22
release), formatting, Clippy, and 41 repository tests passed; fresh full gates
remain required.

Negative controls are `empty-main-stale-mutant.patch` (stale main ID),
`full-main-cpu-mutant.patch` (hardcoded install CPU),
`full-restart-cpu-mutant.patch` (hardcoded restart CPU),
`detached-chain-guard-repro.patch` (removed detached-chain guards),
`refill-short-buffer-repro.patch` (removed output-buffer preflight), and
`refill-sheaf-guards-repro.patch` (removed sheaf size/capacity guards). Their
logs preserve the expected failures, and the scratch reproductions above
preserve the original failures.

## Verification boundary

Miri job `1331f1ee2a9b` remains pending for the earlier refill-only snapshot.
Jobs `f092c4e176ae`, `5e7bdf622bf1`, and `bce34eb7d1e0` passed 68/68 on their
respective snapshots; `5e7bdf622bf1` has `matches_index=false` after the sheaf
guards were staged, while `bce34eb7d1e0` matches the earlier staged hash
`1d701b9e49c9750367274f83838ac906b0a88b2e9b74f7e6a40d5faf2c4d8a80`.
Those results, the earlier 1,895-test workspace receipt, payload image
`eb3d0f2ff6f73a4e6bcec169da296f59ce219a4697e1531dabaa84ca450ed99b`, and QEMU
job `ae9109051c76` (20/20 with the metadata caveat) predate the restart-loop
correction and are historical evidence. Fresh debug workspace job
`bf89b6bb5359` passed 1,895 tests with zero failed or ignored and an exact
staged-input match; its log and archive are preserved. Fresh release workspace
and the full current SLUB Miri group plus `free_tests` (including
`sheaf_tests`) are required, along with payload and QEMU, after the original
job finishes and memory is safe.

A real threaded interleaving, direct pinned-C differential for the new
post-relock helpers, live scheduler/IRQ execution, and CPU migration during
the window remain open. The pinned prefill/return/refill API family
(`kmem_cache_prefill_sheaf`, `kmem_cache_return_sheaf`,
`kmem_cache_refill_sheaf`, `kmem_cache_alloc_from_sheaf_noprof`, and
`kmem_cache_sheaf_size`) also has no Rust entry and remains unimplemented.
