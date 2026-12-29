# Final free-list insertion preflight — 2026-12-30

Scratch export only; base `b2a439737e0374634b219ca7f15071383e0a65ed`.
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
`/home/jeremy/ferrinux` and the isolated Miri job were not changed.

## Counterexample and repair

The regression allocates a single order-0 pool slab with no free buddy and
corrupts the destination `free_area[0].free_list[mt].next` link to
`LIST_POISON1`. The real final `__add_to_free_list` returns `CorruptList` after
the SLUB record/accounting, PCP state, and page metadata have changed. The
pre-fix log shows the expected error followed by the vmstat loss from
`(0, 4096)` to `(0, 0)`; the valid-head control passes.

`preflight_buddy_merges` now returns the final same-migratetype merge plan, and
`preflight_add_to_free_list` validates the final migratetype and destination
head's `next` link read-only before the SLUB record/accounting commit and at
the buddy free entry. The fixed regression preserves the pool, page metadata,
vmstat, PCP state, free-area links, and counters, then repairs `next` and
retries successfully. Map-changing merge plans and later recovery remain open.

## Verification

- `regression-before.log.gz`: expected `CorruptList` followed by the vmstat
  ownership-loss assertion failure.
- `regression-after.log.gz`: the new final-insertion regression passes.
- `focused-pool.log.gz`: all six focused pool release tests pass, including the
  earlier PCP, first-buddy, and second-buddy controls.
- Complete SLUB: **365 passed** in debug and release (`slub-debug.log.gz`,
  `slub-release.log.gz`). Complete buddy: **164 passed** in debug and release
  (`buddy-debug.log.gz`, `buddy-release.log.gz`).
- Clippy for `slub` and `buddy --all-targets` is clean (`clippy.log.gz`).
- Authoritative official staged workspace: `workspace.log.gz`, exit 0,
  **2101 passed**, 364 result blocks, zero failed/ignored, with the same four
  pre-existing `drivers-i2c`/`memblock` warnings.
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
