# Directional `do_munmap` repair evidence — 2026-12-28

Base for the pre-repair probe: the consolidated resume patch from the local
handoff, combining the recovery lineage through `20a2cc28` with the directional
implementation in the main checkout. The staged `main` candidate is not promoted.

## Baseline and fixed matrix

`matrix-before.log.gz` records the old batch implementation. A/2, AB/2, and
AB/3 incorrectly returned `Ok(())` with final survivors instead of the pinned
partial/original states. A/1 preserved the original after `-ENOMEM`; A/3 and
AB/4 returned success with the expected values but did not prove split object
identity.

`matrix-after.log.gz` records the fixed run through the real `do_munmap` caller:

| case | return | ranges `(start,end,pgoff)` |
|---|---|---|
| A/1 | `-ENOMEM` | `[1,5)@0` |
| A/2 | `-ENOMEM` | `[1,3)@0 [3,5)@2` |
| A/3 | success | `[1,3)@0 [4,5)@3` |
| AB/2 | `-ENOMEM` | `[1,5)@0 [5,9)@0` |
| AB/3 | `-ENOMEM` | `[1,3)@0 [3,5)@2 [5,9)@0` |
| AB/4 | success | `[1,3)@0 [7,9)@2` |

Addresses in the table are in units of `0x1000`; ranges are half-open.

`identity.log.gz` checks actual backing slot identities: new left/right split
records survive successful splits, original detached records are released, and
a failed later split retains the completed start split and original objects.
`full-capacity.log.gz` covers 65-slot failure and 64-slot success with temporary
storage above the logical limit in both backed and inline stores.
`retry.log.gz` covers retry after a later split failure and recycling of the
neighboring object.

## Implemented contract

`VMA_STORAGE_CAP = MAX_VMAS + 2` is temporary storage for two boundary splits;
`MAX_VMAS` remains the logical new-mapping limit. `split_vma_below` allocates
and writes the new left record before changing the original or sorted index.
`split_vma_above` preserves the existing right-split entry point for other
callers while allowing temporary storage for `do_munmap`. Target records are
marked without being freed, validated, and removed in address order with index
adjustment. `locked_vm` is changed only after successful release. Existing
right-split and `replace_all` recovery code remains present.

New trait methods have compatibility defaults for external stores; both
in-tree stores are migrated. The default start-split operation returns
`-ENOSYS` rather than simulating an unsupported operation.

## Gates and remaining gaps

- `native-debug.log.gz` and `native-release.log.gz`: all 46 mmap tests pass in
  each profile (6 boundaries + 21 mmap + 19 slab tests).
- `clippy.log.gz`: `cargo clippy --locked -p mmap --all-targets -- -D warnings`
  passes.
- `main-workspace.log.gz`: job `298983c7ddc4` passed 1,954 tests with zero
  failures and zero ignores; all 10 staged Rust blob identities matched and the
  original log was reviewed and acknowledged.
- `checked-read.log.gz`: the explicit lib regression passes. It shortens the
  backing window after slab creation and verifies that `do_munmap` returns
  `-ENOMEM` instead of treating the unreadable VMA as absent, then preserves the
  original record and recycling path. Its Miri run remains pending.
- `mremap-read-before.log.gz` and `mremap-read-after.log.gz`: the older
  `do_mremap` lookup returned `-EINVAL` for a backing read failure; the checked
  caller now returns `-ENOMEM` and preserves the original VMA. The full mmap
  debug suite also passes after this caller fix. Its fresh workspace and Miri
  runs remain pending.
- `madvise-read-before.log.gz`: a temporary probe showed `do_madvise` returning
  `-ENOMEM` after changing the second VMA’s flags from `1` to `131073` when the
  first VMA’s read failed. The fixture was restored; checked coverage reads and
  pre-mutation validation remain required, with fresh workspace and Miri runs
  pending.
- Full release workspace, affected Miri, payload/QEMU, and live SMP/IRQ/scheduler/
  CPU-hotplug/direct-C verification remain pending.
- No repository C oracle or reliable `vm_area_dup` fault-injection harness was
  found. The runtime C differential remains open; these Rust probes are not a
  substitute for it.
- Maple Tree, page-table, userfaultfd, and `MAP_FIXED` abort behavior remain
  unimplemented or unverified. Original-record write failure, release failure,
  dual-error cleanup ownership, and direct pool-inuse observation also remain
  open. Post-release partial failure is not claimed to be rollback.
