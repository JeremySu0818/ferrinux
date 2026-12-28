# Free-page order preflight verification

## Failed snapshot attempt

Job `8305f362ed54` ran at HEAD `37818f2bd9d07a4a612ef317841d6b9c45220169`
with staged Rust snapshot `177f05159ef65657b2a54499beea842da2dd7f8086aff3a6aa6d57a3d8788da3`.
It exited `101`; `matches_index=true` describes only the staged Rust inputs.
The raw log is `native-snapshot-failed-8305f362ed54.log.gz`, and the job receipt is
`native-snapshot-failed-8305f362ed54-job.json`.

The debug targets completed successfully up to `slub_init_oracle_dump`, including
the new immediate and deferred order regressions. That target failed because the
Rust-only snapshot did not contain
`tools/oracle/slub-init/scenarios.txt`. The command used `&&`, so the release
profile did not run. This is a missing-test-input failure, not a passing full
native gate and not an observed allocator regression.

## Passing live native run

Job `75eaf1018ad7` ran the complete debug and release SLUB crate in the live
tree at HEAD `37818f2bd9d07a4a612ef317841d6b9c45220169`, with exit `0`.
The raw log is `native-live-passed-75eaf1018ad7.log.gz`, and the receipt is
`native-live-passed-75eaf1018ad7-job.json`. Each profile passed **312 tests**
across 27 integration targets plus doc-tests, with zero failed and zero ignored
cases. The live Rust/tools worktree matched the index when inspected.

This receipt covers the staged zone/order guard and the immediate last-free and
deferred-callback regressions only. Later scratch-only deferred-enqueue and
deferred-shrink changes are not included. Workspace, release-workspace, Miri,
payload, QEMU, and live SMP/IRQ/CPU-hotplug gates remain separate and open.

## Deferred enqueue and shrink counterexamples

The distinguishing input is a `SLAB_TYPESAFE_BY_RCU` cache with a two-object
slab at PFN 0 and an empty partial slab at PFN 3060. Setting the compound order
byte to `MAX_PAGE_ORDER + 1` distinguishes the early free-page validation from
the old deferred path.

- `deferred-enqueue-order-before.log.gz`: the old enqueue returned `Ok(())`, with
  `inuse=0` and one pending RCU entry. The fixed trace returns
  `BuddyObjError::OrderRange`, preserves `inuse=1`, the 4096-byte charge, and an
  empty queue, then repairs and drains the retry.
- `deferred-shrink-order-before.log.gz`: removing only the scratch shrink guard
  returned `Ok(0)` instead of the expected order error. The fixed trace preserves
  the partial list, counters, slab record, and charge before repair and retry.
- `scratch-affected-debug.log.gz` and `scratch-affected-release.log.gz`: the scratch
  affected targets passed 27 free, 15 RCU, 51 sheaf, 15 shrink, and 22 slab
  tests in each profile.
- `live-affected-debug.log.gz` and `live-affected-release.log.gz`: the same affected
  targets passed with the combined live candidate.

The earlier `75eaf1018ad7` native pass is retained as historical evidence for
its smaller snapshot. Job `336fb58c0e32` then passed the complete combined
candidate in the live tree at the same HEAD: **314 tests in each profile**, with
zero failed and zero ignored cases across 27 integration targets plus doc-tests.
Its raw log is `native-combined-passed-336fb58c0e32.log.gz`, and its receipt is
`native-combined-passed-336fb58c0e32-job.json`; the live Rust/tools worktree
matched the staged index when inspected. This covers the deferred-enqueue and
shrink changes, but not the separate alignment candidate. The debug workspace
gate passed separately as described below; release-workspace, Miri, payload,
QEMU, and live SMP/IRQ/CPU-hotplug gates remain open.

## Separate scratch alignment candidate

An odd-PFN slab marked as order 1 provides a neighboring distinguishing input.
`misaligned-shrink-before.log.gz` records the old vmstat-underflow panic.
`misaligned-shrink-after.log.gz` and the final debug/release logs record the scratch
`MisalignedFree` result with the slab, partial list, counters, and 4096-byte charge
preserved, followed by successful repair and shrink. The scratch alignment and
range checks also passed the affected targets in both profiles
(`misaligned-affected-debug.log.gz` and `misaligned-affected-release.log.gz`). This is a
scratch record; the live alignment candidate and its gates are recorded below.

## Workspace gate

Job `1ebf8c9ff83c` ran `cargo test --workspace --locked` with one Cargo worker
at the same HEAD. The original `workspace-combined.log.gz` records the base,
pin, staged raw diff, command, all target results, and final `Exit 0`. Inspection
found 351 result blocks and **1,926 passed tests**, with zero failed, zero
ignored, and no running-count mismatches. The runner receipt is
`workspace-runner-1ebf8c9ff83c.log.gz`, and the job receipt is
`workspace-1ebf8c9ff83c-job.json`.

The log's warnings are limited to `drivers-i2c` and `memblock`; touched SLUB
formatting and Clippy checks were clean. This is a debug workspace result only.
Release workspace, fresh Miri, payload, QEMU, and live SMP/IRQ/CPU-hotplug gates
remain open; that run predates the live alignment candidate.

## Live alignment and range gates

Job `84890fc8d4e6` passed the complete native SLUB crate at HEAD
`bb4b3bef8266b4b4ff2ca843cdb0793c654a86ff`: **316 tests in each profile**, with
zero failed and zero ignored cases. The raw log is
`native-alignment-passed-84890fc8d4e6.log.gz`, and the receipt is
`native-alignment-passed-84890fc8d4e6-job.json`.

Job `e8f54db0c432` then passed the debug workspace with one Cargo worker:
**1,928 tests**, with zero failed, zero ignored, and no running-count
mismatches. The original `workspace-alignment.log.gz` records the base, pin,
staged raw diff, command, all target results, and final `Exit 0`. The runner
receipt is `workspace-runner-e8f54db0c432.log.gz`, and the job receipt is
`workspace-e8f54db0c432-job.json`.

These runs include the `MisalignedFree` and `BadRange` regressions. Release
workspace, fresh Miri, payload, QEMU, and live SMP/IRQ/CPU-hotplug gates remain
open. The merged PCP scratch candidate below is not included.

## Evidence boundary

The injected metadata corruptions exercise Rust fail-loud ownership protection.
The pinned C paths use VM_BUG/fatal diagnostics rather than recoverable error
returns, so these traces do not claim C retry parity or live SMP closure.

## Merged PCP scratch candidate

The scratch preflight now retains zone, order, alignment, and range checks and
adds PCP-capacity validation after them. `merged-pcp-focused-restored.log.gz`
passes the deferred callback and production enqueue regressions;
`merged-pcp-before.log.gz` and `merged-pcp-callback-before.log.gz` retain the
old `Ok`/ownership-loss outcomes. The affected scratch targets passed 28 free,
16 RCU, 51 sheaf, 17 shrink, and 22 slab tests in both profiles
(`merged-pcp-affected-debug.log.gz` and `merged-pcp-affected-release.log.gz`).
The candidate is now in the live tree with focused and affected regressions,
including combined order/PCP and zone/PCP precedence (`merged-pcp-zone-precedence.log.gz`
and `merged-pcp-zone-free-debug.log.gz`). Full native job `153dc6ac6215` passed
**318 tests in each profile** (`native-merged-pcp-passed-153dc6ac6215.log.gz` and
`native-merged-pcp-passed-153dc6ac6215-job.json`). Debug workspace job
`720eff319ae4` passed **1,930 tests** (`workspace-merged-pcp.log.gz`,
`workspace-runner-720eff319ae4.log.gz`, and `workspace-720eff319ae4-job.json`).
The live zone/PCP regression was then revalidated: native job `79ac3d8adceb`
passed **318 tests in each profile** (`native-pcp-amended-passed-79ac3d8adceb.log.gz`
and `native-pcp-amended-passed-79ac3d8adceb-job.json`), and debug workspace job
`1b31ae23362a` passed **1,930 tests** (`workspace-pcp-amended.log.gz`,
`workspace-runner-1b31ae23362a.log.gz`, and `workspace-1b31ae23362a-job.json`).
Release workspace, fresh Miri, payload, QEMU, and live SMP/IRQ/CPU-hotplug gates
remain open.

## RCU continuation promotion recovery

The scratch reproduction in `rcu-pop-before.log.gz` shows the first sheaf freed,
`pending=32`, and `invoked=0` after continuation promotion fails. The fixed
`rcu-pop-after.log.gz` preserves all 33 entries, `invoked=0`, and the first sheaf
before repair drains them exactly once. Live focused and affected targets pass
28 free, 17 RCU, 51 sheaf, 17 shrink, and 22 slab tests in both profiles. Full
native job `75193a1877f0` passed **319 tests in each profile**
(`native-rcu-pop-passed-75193a1877f0.log.gz` and
`native-rcu-pop-passed-75193a1877f0-job.json`). Debug workspace job `08d8f01cc115`
passed **1,931 tests** (`workspace-rcu-pop.log.gz`,
`workspace-runner-08d8f01cc115.log.gz`, and `workspace-08d8f01cc115-job.json`).
Release workspace, fresh Miri, payload, QEMU, and live SMP/IRQ/CPU-hotplug gates
stay open.

## Prefetched sheaf empty-pop scratch candidate

The fallback mutant in `prefetch-empty-pop-fallback-before.log.gz` returns
`Some(0xC)` instead of `None` on the third pop and consumes the main sheaf. The
corrected `prefetch-empty-pop-after-debug.log.gz` and
`prefetch-empty-pop-after-release.log.gz` return `B`, `A`, then `None`, while the
main sheaf retains `C` and size 1. The full sheaf suite passes 52 tests in both
profiles (`prefetch-sheaf-suite-debug.log.gz` and
`prefetch-sheaf-suite-release.log.gz`); formatting and Clippy are clean. No Rust
Maple Tree consumer exists yet, so this remains scratch-only; prefill/refill/return
integration and the full gates stay open.

## Bulk allocation slow-error fast-prefix cleanup

The pre-fix regression `bulk_alloc_slow_error_still_frees_fast_path_object`
takes one object through the PCS fast path and injects `LIST_POISON1` into a
second slab's partial-list link. The slow refill returns `ListCorrupt`; the old
caller propagated that error without freeing the fast object, leaving slab 921
at `inuse=2`, freelist head `2` (`bulk-alloc-error-before.log.gz`). The fixed
caller performs the pinned false-return cleanup for both `Ok(false)` and `Err`,
returning the object to slab 921 (`inuse=1`, head `0`) and preserving the original
error. Repairing the link and retrying succeeds without reusing that object.

The exact-retry `free_tests` target passes 29/29 in debug and release, and the
complete SLUB native suite passes **320 tests in each profile**
(`bulk-alloc-error-exact-free-debug.log.gz`,
`bulk-alloc-error-exact-free-release.log.gz`,
`bulk-alloc-error-final-slub-debug.log.gz`, and
`bulk-alloc-error-final-slub-release.log.gz`). Formatting and Clippy are clean
(`bulk-alloc-error-exact-clippy.log.gz`). An initial parallel native rerun hit
`SIGBUS`/disk quota; those failed attempts are retained as
`bulk-alloc-error-final-slub-debug-failed.log.gz` and
`bulk-alloc-error-final-slub-release-failed.log.gz`, and the separate retries
passed. Debug workspace job `ddb87e8d084a` passed **1,932 tests** with 351
result blocks and matching staged identity
(`workspace-bulk-alloc-error-exact-retry.log.gz`,
`workspace-runner-ddb87e8d084a.log.gz`, and
`workspace-ddb87e8d084a-job.json`). The earlier `f6fb6ff73223` workspace
predates the exact assertion and is historical. This is a fast-prefix cleanup
fix only: the public-free remainder contract and count-aware cleanup after a
partially produced slow refill remain open.

## Refill freelist preflight

`bulk_refill_rejects_bad_freelist_before_detach` builds a slab with 61 allocated
and three free objects, then writes a raw next address for object index 999.
The pre-fix trace in `bulk-refill-preflight-before.log.gz` shows the same
`ObjectIndexOutOfRange(999)` error but with slab 921 detached (`inuse=64`,
freelist `-1`, off partial) and `p[0]` overwritten. The refill-only preflight
runs under the node lock after collection selection and before the partial move
or freelist detach, returning the same error with `(61, 61, true, 1, sentinel)`
unchanged. Direct partial-collection callers do not enable this guard.

The affected free, sheaf, and shared partial-collection targets pass 30, 51, and
3 tests in both profiles. The complete SLUB native suite passes **321 tests in
each profile** (`bulk-refill-preflight-slub-debug.log.gz` and
`bulk-refill-preflight-slub-release.log.gz`); formatting and Clippy are clean
(`bulk-refill-preflight-clippy.log.gz`). An initial full debug link failed with
`SIGBUS`; its log is retained as `bulk-refill-preflight-slub-debug-failed.log.gz`,
and the separate retry passed. Debug workspace job `75a7c5c0554a` passed
**1,933 tests** with 351 result blocks and matching staged identity
(`workspace-bulk-refill-preflight.log.gz`,
`workspace-runner-75a7c5c0554a.log.gz`, and
`workspace-75a7c5c0554a-job.json`).

## Public bulk RCU continuation preflight

`public_bulk_invalid_continuation_preserves_all_ownership` ports the former
compaction probe with before/after snapshots. Before the fix, the same
`SlabNotFound(continuation_pfn)` error left `p` compacted and changed the
committed slab from `inuse=3` to `1` (`public-bulk-continuation-before.log.gz`).
The public entry now validates every existing slab-owned continuation before
the first free group, returning the same error with the original `p`, both slab
inuse counts, slab count, and RCU pending count unchanged. The check is read-only
and does not change the public API or add a remaining-count result.

The affected free, RCU, sheaf, and shrink targets pass 31, 17, 51, and 17 tests
in both profiles. The complete SLUB native suite passes **322 tests in each
profile** (`public-bulk-preflight-slub-debug.log.gz` and
`public-bulk-preflight-slub-release.log.gz`); formatting and Clippy are clean
(`public-bulk-preflight-clippy.log.gz`). Debug workspace job `212d3a49f41e` passed
**1,934 tests** with 351 result blocks and matching staged identity
(`workspace-public-bulk-continuation.log.gz`,
`workspace-runner-212d3a49f41e.log.gz`, and
`workspace-212d3a49f41e-job.json`). Later post-builder errors and other direct
recovery paths remain open.

## Internal flush continuation preflight

The same fixture also calls `sheaf_flush_unused` with four objects ordered so
an earlier group commits before the invalid deferred continuation is reached.
The pre-fix trace in `internal-flush-continuation-before.log.gz` shows the
failing slab at `inuse=2` and the sheaf reduced from four objects to three.
The internal bulk and remainder-aware flush entries now validate existing
continuations before the first group, preserving the sheaf's four objects and
all slab/RCU state. The affected free, RCU, sheaf, shrink, flush, and defer
targets pass in both profiles. The complete SLUB native suite passes **322 tests
in each profile** (`internal-flush-preflight-slub-debug.log.gz` and
`internal-flush-preflight-slub-release.log.gz`); formatting and Clippy are clean
(`internal-flush-preflight-clippy.log.gz`). Debug workspace job `b8ff48943a7e`
passed **1,934 tests** with 351 result blocks and matching staged identity
(`workspace-internal-flush-continuation.log.gz`,
`workspace-runner-b8ff48943a7e.log.gz`, and
`workspace-b8ff48943a7e-job.json`). Later post-builder errors and other direct
recovery paths remain open.

## PCS fallback underflow preflight

`pcs_fallback_underflow_preserves_earlier_batch` uses a one-slot main sheaf and
a second slab with inconsistent `inuse=0`. Before the fix, the first PCS batch
succeeded, then the slow free returned `InuseUnderflow(0,1)` with the main sheaf
at size 4 and its last slot overwritten (`pcs-underflow-before.log.gz`). The
`free_to_pcs_bulk` entry now validates every slab's complete input object count
before partitioning or pushing, returning the same error with the original main
sheaf, input order, and slab counters unchanged. The affected free, RCU, sheaf,
flush, and shrink targets pass in both profiles. The complete SLUB native suite
passes **323 tests in each profile** (`pcs-underflow-slub-debug.log.gz` and
`pcs-underflow-slub-release.log.gz`); formatting and Clippy are clean
(`pcs-underflow-clippy.log.gz`). Debug workspace job `0dd2f4c3d667` passed
**1,935 tests** with 351 result blocks and matching staged identity
(`workspace-pcs-underflow.log.gz`, `workspace-runner-0dd2f4c3d667.log.gz`, and
`workspace-0dd2f4c3d667-job.json`). Later post-builder errors and objects already
transferred before other fallback failures remain open.

## Non-sheaf bulk underflow preflight

`non_sheaf_bulk_underflow_preserves_earlier_group` orders a valid tail object
before an `inuse=0` object in the non-sheaf public loop. Before the generalized
count guard, the valid group committed and the later slow free returned
`InuseUnderflow(0,1)` (`non-sheaf-underflow-before.log.gz`). The public non-sheaf
entry now applies the same complete per-slab count check before the first group,
preserving `p` and both slab counters. The complete `free_tests` target passes
33 tests, and the complete SLUB native suite passes **324 tests in each profile**
(`non-sheaf-underflow-slub-debug.log.gz` and
`non-sheaf-underflow-slub-release.log.gz`); formatting and Clippy are clean
(`non-sheaf-underflow-clippy.log.gz`). Debug workspace job `feadaf23db6a` passed
**1,936 tests** with 351 result blocks and matching staged identity
(`workspace-non-sheaf-underflow.log.gz`,
`workspace-runner-feadaf23db6a.log.gz`, and
`workspace-feadaf23db6a-job.json`). Later post-builder errors and objects already
transferred before other fallback failures remain open.
