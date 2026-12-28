# Runtime page-reference recovery — 2026-12-29

Base implementation: `28311e16cae15fe08b3b136606d55187fc03161e`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Status: partial `smp`/allocator recovery; not closure of MM, VMA, allocator,
or SMP.

## Contract and first divergence

Pinned `__alloc_pages_noprof` (`mm/page_alloc.c:5556-5565`) calls
`set_page_refcounted` after a successful frozen allocation
(`mm/internal.h:691-696`). Pinned `___free_pages` (`mm/page_alloc.c:5610-5633`)
calls `put_page_testzero` before `__free_frozen_pages`; only the 1 -> 0
transition releases the page. A page with two references therefore survives
the first free and is released by the second.

The baseline Rust `BuddyObjModel::free_page` never dropped the reference and
freed on every call. The distinguishing input is a live order-0 page with
refcount 2: pinned and corrected Rust produce refcount 1 and a non-buddy
page after the first free, then refcount 0 and a buddy page after the second.
The baseline produced a buddy page with refcount 2 after the first free
(`refcount-before.log.gz`).

Frozen SLUB allocation/free is a separate contract: `alloc_slab_page` uses
`alloc_frozen_pages` and `__free_slab` uses `free_frozen_pages`
(`mm/slub.c:3339-3365`, `:3522-3537`). Those callers must not acquire or
drop public references. `alloc_pages_exact` additionally establishes one
reference on each retained tail page and frees only the unused suffix through
`__free_pages_ok` (`mm/page_alloc.c:5689-5705`).

## Implementation

- `PageObj` carries the pinned signed `AtomicI32` at offset 52 and now exposes
  add/sub, increment/decrement, return/test, conditional increment, final-drop,
  and freeze/unfreeze operations with the pinned ordering and fail-loud invalid
  states.
- `BuddyObjModel::alloc_pages_noprof` is the public runtime allocation wrapper;
  the internal frozen walk remains available to frozen callers.
- `BuddyObjModel::free_page` performs the runtime final-drop transition and
  preserves a surviving allocation. Non-compound high-order tail chunks follow
  the pinned fallback loop.
- `make_alloc_exact` establishes retained-tail references and frees the unused
  suffix. Whole-block preflight rejects invalid retained pages before the first
  write; actual free-operation failures are not described as rollback.
- SLUB and large-kmalloc frozen frees use `free_frozen_pages`; payload Q/W uses
  the public runtime wrapper and runtime free. Exact-allocation tail handling is
  in the buddy model rather than the x86 entry file.

## Verification

The disposable candidate's focused regressions cover refcount 2 -> 1 -> 0, the
refcount-1 control, public versus internal allocation, exact retained tails,
atomic RMW, conditional increment, freeze/unfreeze, invalid-state preservation,
and an invalid later exact-split tail that must not modify an earlier tail.
The before/after preflight logs are `exact-split-preflight-before.log.gz` and
`exact-split-preflight-after.log.gz`; the final focused and buddy/SLUB Clippy
logs are `focused-tests-final.log.gz` and `clippy-buddy-slub-final.log.gz`.

The post-formatting staged debug workspace passed 2,036 tests with exit 0;
the original log is `../page-refcount-runtime-workspace-final-format-3.log.gz`.
The final live release workspace also passed 2,036 tests with exit 0; its raw
log and receipt are `release-workspace-final-format.log.gz` and
`release-workspace-final-format-job.json`.
Fresh pinned differentials match in the staged scratch export: buddy allocation
(260 lines) and free (558 lines), SLUB init (2,583 lines), reclaim (25
scenarios), SMP (7), and offline (6). Their logs are `buddy-alloc-differential.log.gz`,
`buddy-free-differential.log.gz`, `slub-init-differential.log.gz`,
`slub-reclaim-differential.log.gz`, `slub-smp-differential.log.gz`, and
`slub-offline-differential.log.gz`; raw dump pairs and hashes are recorded in
`differential-manifest.json`. Debug and release SLUB/buddy suites pass there.

## Safety and ownership review

The `PageObj` layout remains 64 bytes with 16-byte alignment and the signed
refcount at offset 52; the new operations use the existing atomic word and add
no unsafe blocks. `set_page_refcounted` requires a non-tail page with refcount
zero. The public allocation wrapper treats a violation as a model invariant
panic rather than freeing a page that may still have another owner.
`free_page` drops the reference before list mutation, and a non-final drop
returns with the allocation and its other references intact. Frozen callers
use the separate frozen-free operation. Exact-split preflight checks every
page before the first write; no reference or list ownership is transferred by
the preflight itself.

## Review and remaining failure boundaries

The exact-split regression with an invalid reference on retained tail 2 first
showed tail 1 changing from 0 to 1 before the error. Whole-block preflight now
checks existence, buddy membership, zone, and retained-tail preconditions
before the first write; `exact-split-preflight-before.log.gz` and
`exact-split-preflight-after.log.gz` retain both outcomes. Errors from the
actual `__free_pages_ok` operations can still leave earlier suffix frees
committed; they are not described as rollback and need separate recovery
analysis. `make_alloc_exact` retains the pinned non-compound precondition and
zero-count behavior rather than adding a new arbitrary size restriction.

Two tmpfs debug attempts failed during linking with `Bus error` and ran zero
tests; their logs are `../page-refcount-runtime-workspace-final-format-failed.log.gz`
and `../page-refcount-runtime-workspace-final-format-failed-2.log.gz`. The
root-filesystem retry passed and is the debug result recorded above.

An isolated release attempt (`84aaeca89bf1`) failed before running tests:
`--rust-snapshot` exports `rust/` and `tools/tests/run_miri.py`, but the ACPI
test includes the root `tests/fixtures/acpi/fadt-2048.bin`, which is outside
that export. The raw log and receipt are `release-snapshot-failure.log.gz` and
`release-snapshot-failure-job.json`; they record exit 101, zero test result
blocks, and a snapshot digest matching the staged Rust index. No release result
is claimed from that attempt; the subsequent live-tree pass is recorded above.
Fresh Miri remains blocked by memory admission. Real SMP scheduling, IRQ
interleaving, CPU hotplug, runtime page-table movement, `VM_ACCOUNT`, and live
syscall verification remain open. The rejected global RCU current-CPU
projection is not a production fix; caller and GP-thread CPU contexts remain a
separate foundation obligation.

The installed rustfmt reports pre-existing crate-wide formatting differences.
The added exact-split assertion was normalized without reformatting unrelated
code; for the touched test file, candidate and baseline diagnostics retain the
same pre-existing import hunk. Buddy and SLUB Clippy pass. Payload Clippy
remains unavailable as a clean host gate because the `no_std` crate cannot use
the host panic-unwind setup; `clippy-payload-final.log.gz` retains that failure
after supplying the generated build-info file, and
`clippy-payload-missing-generated.log.gz` retains the earlier export attempt.
