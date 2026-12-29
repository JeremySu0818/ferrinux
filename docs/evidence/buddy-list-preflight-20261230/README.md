# First-buddy list preflight — 2026-12-30

Scratch export only; base `796c133e46b0b6f3b75f9ca91ea737ed59df8e52`.
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
`/home/jeremy/ferrinux` and the isolated Miri job were not changed.

## Counterexample and repair

The pinned `__free_slab` sequence clears SLUB metadata and unaccounts before
its void buddy-free call (`mm/slub.c:3522-3536`). In the Rust model,
`__free_one_page_core` can subsequently reject a free buddy's intrusive list
after those mutations. The regression seeds an even/odd pair of order-0 buddies,
allocates one as a pool slab, and changes the other buddy's `prev` link to
`LIST_POISON2` while leaving `next` valid.

The pre-fix valid-buddy control passes. The corrupted case returns the expected
`CorruptList`, but the vmstat changes from `(0, 4096)` to `(0, 0)`, proving that
SLUB ownership was already lost. `fixture-attempt.log.gz` and
`fixture-probe.log.gz` retain the earlier setup attempts; they are not the
counterexample evidence.

`BuddyObjModel` now validates the first merge iteration read-only: buddy
presence/state, zone identity, migratetype compatibility, and both
`del_page_from_free_list` link resolutions. The check runs before the SLUB
record/accounting commit and at the buddy free entry. The fixed regression
preserves the pool, page metadata, vmstat, PCP state, and buddy links, then
repairs `prev` and retries successfully. Later merge iterations and other
intrusive-list recovery remain open.

## Verification

- `regression-before.log.gz`: expected `CorruptList` followed by the vmstat
  ownership-loss assertion failure.
- `regression-after.log.gz`: the new regression passes.
- `focused-pool.log.gz`: all four focused pool release tests pass, including
  the PCP controls and valid-buddy control.
- Complete SLUB: **363 passed** in debug and release (`slub-debug.log.gz`,
  `slub-release.log.gz`). Complete buddy: **164 passed** in debug and release
  (`buddy-debug.log.gz`, `buddy-release.log.gz`).
- Clippy for `slub` and `buddy --all-targets` is clean (`clippy.log.gz`).
- Authoritative official staged workspace: `workspace.log.gz`, exit 0,
  **2099 passed**, 364 result blocks, zero failed/ignored, with the same four
  pre-existing `drivers-i2c`/`memblock` warnings.
- `cargo fmt -p slub -- --check` passes. The buddy formatter retains the same
  four pre-existing `objfree.rs` hunks as the base file; no new changed-range
  hunk is present (`fmt-buddy.log.gz`, `fmt-buddy-base.log.gz`).

## Remaining boundaries

This is a scratch, host-only increment, not pool, files, SMP, or hotplug
closure. Later buddy-merge iterations, consumer-side release failure injection,
whole-slab production teardown, multi-slab/cache-flag/stale-handle work,
dynamic registry storage, the full 149-test SLUB SMP Miri group, and live
hotplug remain open. No payload/QEMU or live SMP claim is made.
