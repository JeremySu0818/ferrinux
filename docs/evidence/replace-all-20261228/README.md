# VMA `replace_all` recovery evidence — 2026-12-28

Base: `dcd6b9f3db30f64d18378e13e82a0081edfcf372`
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

## Reproduced defect and regression

The base `SlabMmStruct::replace_all` detached the old slot array before all
record writes and allocations succeeded, and discarded surplus-free errors.
A valid one-object-pool replacement therefore returned `-ENOMEM` with an empty
VMA snapshot. `allocation-before.log.gz` preserves that failing base run.

The permanent regression is
`replace_all_allocation_failure_preserves_original` in
`rust/mm/mmap/tests/slab_mm_tests.rs`. It covers both a first fresh-allocation
failure and a failure after one fresh allocation has succeeded. It checks the
original records and slot map, then checks exact subsequent pool capacity so a
partial fresh allocation cannot be leaked. `allocation-after.log.gz` is the
fixed focused run.

From `rust/`, the focused command was:

```sh
cargo test --locked -p mmap --test slab_mm_tests \
  replace_all_allocation_failure_preserves_original -- --exact --nocapture
```

## Implemented transition

The probe preflights old record extents, ownership, uniqueness, free state and
inuse accounting before mutation. It allocates and writes fresh records before
writing reused records, rolls back completed fresh allocations in reverse LIFO
order, checks surplus frees, and publishes the dense slot map only after the
preparation/cleanup phase. The fresh-address array is the undo log; no multi-KiB
record table is placed on the stack.

Reused writes and surplus frees use fail-loud assertions after that preflight,
as an invariant guard rather than a recovered-error path. A post-preflight
violation is not claimed to be rolled back. Cleanup-failure injection, dual-error
retry behavior, and post-preflight write/free ownership remain open.

## Gates and evidence boundaries

- `native-debug.log.gz` and `native-release.log.gz`: all 39 mmap tests pass in
  each profile (6 boundaries + 21 mmap + 12 slab tests).
- `clippy.log.gz`: `cargo clippy --locked -p mmap --all-targets -- -D warnings`
  passes.
- `workspace-final.log.gz`: job `f59312215245`, 351 result blocks, **1,947
  passed, 0 failed, 0 ignored**, exit 0; staged blob identity was checked before
  acknowledgement.
- Miri job `a7e0d2701651` was launched from snapshot
  `ea41e0b029c3a0ae109ef6bf1cb1aa820574b70fe8c94dce8c5cda4fbccdc87e` with
  `matches_index: true`; its result is not claimed in this README yet.

`cargo fmt --check -p mmap` also reports pre-existing formatting differences in
untouched `lib.rs` and the repository's original import style. No unrelated
reformatting is included in this unit.

The full final SLUB/Miri group, payload, QEMU, public-bulk remainder,
prefill/Maple Tree, and live SMP/IRQ/scheduler/CPU-hotplug/direct-C differential
remain open. This evidence does not promote or publish any commit.
