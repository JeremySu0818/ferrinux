# Pool PCP-drain preflight — 2026-12-30

Scratch export only; base `7843c96a52b953994802af8039d23af5c2b82ecd`.
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
`/home/jeremy/ferrinux` and its running snapshots were not changed.

## Counterexample and repair

The pinned `__free_slab` sequence clears SLUB metadata and unaccounts before its
void buddy-free call (`mm/slub.c:3522-3536`). The Rust mirror exposed a later
recoverable buddy error after those mutations. An order-0 pool slab with an
out-of-range PFN in the PCP list visited by the second drain iteration returned
`BadRange` after the vmstat charge and PCP bookkeeping had changed.

`BuddyObjModel::preflight_free_frozen_pages` now performs read-only prepare,
trylock, split-geometry, and selected-PCP-drain checks on a copied `PcpState`.
`free_slab` calls it before `free_record` and vmstat unaccount; the buddy free
entry calls it before its own prepare/commit path. The simulation validates only
entries the current batch would actually visit. Later intrusive buddy-list
recovery remains open.

The regression requires the exact `BadRange` error and checks that the pool
base/head/inuse, vmstat, page metadata, PCP state, and slab membership remain
unchanged. Repairing the injected PCP state and retrying returns the same slab
to the buddy. A neighboring control confirms that an unvisited bad PCP entry
does not incorrectly reject a release.

## Verification

- Pre-fix `regression-before.log.gz`: the desired regression fails because the
  vmstat changes from `(0, 4096)` to `(0, 0)`. The diagnostic trace
  `regression-before-trace.log.gz` records the actual `BadRange` and mutated
  PCP state.
- Fixed `regression-after.log.gz`: all three focused release tests pass,
  including the new regression and unvisited-entry control.
- Complete SLUB: **362 passed** in debug and release (`slub-debug.log.gz`,
  `slub-release.log.gz`). Complete buddy: **164 passed** in debug and release
  (`buddy-debug.log.gz`, `buddy-release.log.gz`).
- Clippy for `slub` and `buddy --all-targets` is clean (`clippy.log.gz`).
- Authoritative official staged workspace: `workspace-retry.log.gz`, exit 0,
  **2098 passed**, 364 result blocks, zero failed/ignored. Its four warnings are
  the existing `drivers-i2c` and `memblock` diagnostics. The staged Rust input
  identity is recorded in `input-identity.txt`.
- `workspace-superseded.log.gz` and `workspace-superseded2.log.gz` are earlier
  passing runs before the final review corrections; they are not authoritative.
  `workspace-quota-failure.log.gz` preserves the `Errno 122` attempt.

## Remaining boundaries

This is a scratch, host-only increment, not pool or SMP closure. Later buddy-list
failures, consumer-side failure injection between a failed buddy return and slot
clearing, whole-slab teardown policy through a real production caller,
multi-slab growth, cache flags, and stale-handle consumers remain open. The full
149-test SLUB SMP Miri group, dynamic registry storage, arbitrary destruction/ID
reuse, and live hotplug also remain open. No payload/QEMU or live SMP claim is
made.
