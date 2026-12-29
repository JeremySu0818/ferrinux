# Second-buddy merge preflight — 2026-12-30

Scratch export only; base `8cbcdf30831c716259e5636c22d0f01a23a6ec40`.
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
`/home/jeremy/ferrinux` and the running isolated Miri job were not changed.

## Counterexample and repair

The regression seeds order-0 buddies at an even PFN and PFN+1, plus an order-1
buddy at PFN+2, then allocates the first block as a pool slab. The first merge
deletes PFN+1; the second would delete the order-1 block at PFN+2. Corrupting
that second buddy's `prev` link to `LIST_POISON2` makes the real path return
`CorruptList` after the SLUB record/accounting and earlier buddy state have
changed. The pre-fix log shows the expected error followed by the vmstat loss
from `(0, 4096)` to `(0, 0)`; the valid-chain control passes.

`preflight_buddy_merges` now walks same-migratetype buddy deletions in merge
order without changing the intrusive lists. It validates each deletion's
migratetype and both link resolutions before the SLUB record/accounting commit
and at the buddy free entry. The fixed regression preserves the pool, page
metadata, vmstat, PCP state, and both buddy links, then repairs `prev` and
retries successfully. Map-changing merges and later recovery remain open.

## Verification

- `regression-before.log.gz`: expected `CorruptList` followed by the vmstat
  ownership-loss assertion failure.
- `regression-after.log.gz`: the new second-merge regression passes.
- `focused-pool.log.gz`: all five focused pool release tests pass, including
  the earlier PCP and first-buddy controls.
- Complete SLUB: **364 passed** in debug and release (`slub-debug.log.gz`,
  `slub-release.log.gz`). Complete buddy: **164 passed** in debug and release
  (`buddy-debug.log.gz`, `buddy-release.log.gz`).
- Clippy for `slub` and `buddy --all-targets` is clean (`clippy.log.gz`).
- Authoritative official staged workspace: `workspace-retry.log.gz`, exit 0,
  **2100 passed**, 364 result blocks, zero failed/ignored, with the same four
  pre-existing `drivers-i2c`/`memblock` warnings.
- `workspace-quota-failure.log.gz` preserves the earlier `Errno 122` attempt.
- `cargo fmt -p slub -- --check` passes. The buddy formatter retains the same
  four pre-existing `objfree.rs` hunks as the base file; no new changed-range
  hunk is present (`fmt-buddy.log.gz`, `fmt-buddy-base.log.gz`).
- Full documentation export result: `documentation-check.txt`.

## Remaining boundaries

This is a scratch, host-only increment, not pool, files, SMP, or hotplug
closure. Map-changing merges, later recovery, consumer-side release failure
injection, whole-slab production teardown, multi-slab/cache-flag/stale-handle
work, dynamic registry storage, the full 149-test SLUB SMP Miri group, and live
hotplug remain open. No payload/QEMU or live SMP claim is made.
