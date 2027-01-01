# Pre-scan resource traversal census repair

## Diagnosis

The regular 4096 MiB boot on image `f045d855…` stopped before PCI scanning.
Read-only GDB probe `dd0d0befea60` recorded `walked=9` from `walk_mem_res`
against `direct_iomem=13` from the unfiltered direct-child census, with
`disabled=0` and `root_ready=1`; the count-check success breakpoint was not
reached. Raw evidence is in `focused-current/early-probe/`.

Pinned `kernel/resource.c` `walk_mem_res` requires
`IORESOURCE_MEM | IORESOURCE_BUSY` and uses the pre-order `find_next_res`
traversal. The original ACPI root windows are correctly linked without
`IORESOURCE_BUSY`, matching the reference census. The Rust assertion incorrectly
counted every direct child, so the four non-BUSY MEM windows caused a false
failure. The ACPI flags and resource ownership were not changed.

## Implementation

- `rust/kernel/resource/src/walk.rs` adds `count_matching_preorder`, a
  full-tree pre-order census. Matching nodes are counted and their descendants
  are suppressed; nonmatching nodes are descended into so nested matches are
  retained. Invalid current links and count overflow return `None`.
- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` uses that census for the
  `walk_mem_res` cross-check. The original unfiltered IOPORT/IOMEM counts are
  retained for the later root-hygiene comparison.
- `rust/kernel/resource/tests/walk_tests.rs` adds regressions for four
  non-BUSY ACPI windows and for nested matches below nonmatching and matching
  parents.

## Evidence and limits

- Focused `resource --test walk_tests`: 11 passed, 0 failed, 0 ignored.
- `cargo clippy --locked -p resource --all-targets`: exit 0.
- `traversal-preorder-probe.rs` and `.log`: 100 deterministic nested/non-BUSY
  trees had identical `count_matching_preorder` and `walk_mem_res` counts.
- The new hunks add no rustfmt diagnostics relative to their pre-edit blob
  versions; existing crate-wide formatting debt is unchanged.
- Debug workspace job `c973308e3b89` passed 2753 tests with 0 failures/ignores
  on the 36-file snapshot. The matching release job and a new payload build are
  separate pending gates.
- The old image's failed boot, all earlier PNP failures, NPROC DIFF-FAIL, and
  the unmodeled legacy IO producers remain open. No live parity or full-goal
  completion is claimed by this repair.

## Invalidation and correction status

A later multi-level differential probe (`traversal-deep-probe/`) found that the
first helper passed `!matches` instead of `matches` as `next_resource`'s
`skip_children` argument. It returned `Some(30)` where the actual walk visited
20 resources. The debug/release jobs and image `031165…` are therefore record-only,
not closure evidence. The production correction now passes `matches` to `next_resource` and includes
the discriminating multi-level host regression. The corrected production helper
matches all 100 multi-level probe trees; debug `f8e99dff64a5` and release
`79e741577f9c` each passed 2754 tests. A new payload remains pending.
