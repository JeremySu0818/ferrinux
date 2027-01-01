# Initial direct-map producer — 2027-01-02

## Implementation

Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The payload now has a live `init_mem_mapping` caller at the pinned setup_arch
position after `reserve_real_mode` and before `reserve_initrd`. The reusable
four-level mapper is in `rust/arch/x86/mm/src/direct_map.rs`; the live owner is
`rust/arch/x86/kernel/kernel-x86-64/src/main.rs`.

- `alloc_low_pages` uses the existing `F16C_PGT_STATE` brk cursor, mapped-range
  memblock allocation, and checked `extend_brk` fallback, then zeroes every
  early page. The after-bootmem leg allocates and zeroes a real buddy order
  span. `after_bootmem` is set immediately after the payload's successful
  `memblock_free_all`, matching `mm_init.c:2668-2670`.
- `init_memory_mapping` preserves the pinned range splitting, page-size
  upgrades, adjacent-range merging, `pfn_mapped` interval merging, and
  top-down RAM walk. The ISA range is mapped first, followed by the trampoline
  selection and top-down mapping.
- The decompressor's existing 64 GiB identity window remains available for
  early page-table writes. The new direct map uses the fixed `nokaslr` base
  `0xffff888000000000`; KASLR memory randomization is not claimed.
- `mark_readonly` preserves all existing root/PDPT entries. Init publication
  preflights conflicting aliases before credential commit and preserves the
  supervisor direct map afterward. The AP trampoline consumes the published
  root and PGD entry.
- Post-mapping callers use the real `max_pfn_mapped`, `max_low_pfn_mapped`, and
  `pfn_range_is_mapped` state instead of the former highest-RAM/4-GiB models.

## Verified evidence

- Final image `b9f82fc37338c21b3912408a18d9202207975a47e3db99f3b6d6538ff2f7afef`
  builds and passes `xtask verify`; build record:
  `dist/build-record-direct-map-final2-20270102.json`.
- Focused `arch-x86-mm` tests: 11 direct-map tests and 17 mm-cell tests pass in
  debug and release, including large/small pages, PGDIR crossing, allocation
  fallback/failure/retry, after-bootmem delegation, and publication conflicts.
  `cargo clippy --locked -p arch-x86-mm --all-targets` and `cargo fmt --check`
  pass.
- Final debug workspace job `c91f23eb7ba5`: exit 0, 2,795 tests passed, no
  failure markers, `matches_index=true`. Raw log and summary are preserved here.
- Final release workspace job `d39b4fdb3dfd`: exit 0, 2,795 tests passed, no
  failure markers, `matches_index=true`. Raw log and summary are preserved here.
- Matched pinned-QEMU 11.1.4 probes at 2048 MiB, four CPUs, with
  `console=ttyS0 panic=-1 nokaslr`, completed the internal snapshot and were
  intentionally killed afterward. `reference-gdb.log` and `candidate-gdb.log`
  contain the raw observations; `differential.json` records the comparison.
- Both sides show the PGD[273] -> PUD -> PMD -> 4 KiB ISA PTE chain and matching
  2 MiB leaf flags. The candidate high alias reads the same bytes as its
  identity mapping. The reference identity address is intentionally unmapped
  after boot, so only its direct-map alias is used.
- Final-image 2048 and 4096 MiB probe boots both reach `NPROC:done` with
  `RC=0`, `BADRC=-22`, and `NULLRC=-14`. The 4096 MiB boot exercises the
  unclamped above-4-GiB path.

## Final3 parser-fix verification

The `nogbpages`/`gbpages` parser now uses ordered whole words, with a regression
for the substring and last-option cases. Final3 image
`89325f19df4a4e5a5e77710f0eaf8618b337ea491963753e2fd1b7f6991ba8c4`
builds and passes `xtask verify`; its build record is
`dist/build-record-direct-map-final3-20270102.json`. Focused tests now total
29 (12 direct-map and 17 mm-cell). Final3 debug exercise passed 2,796 tests,
and release job `f18b673079ea` passed 2,796 with `matches_index=true`.
Final3 2048/4096 MiB probes and the flag256/flag512 comparisons pass. The
final3 GDB observations are in `reference-gdb-final3.log` and
`candidate-gdb-final3.log`. The first final3 clean matrix `ed7e08918753`
failed on a truncated flag512 capture; clean matrix retry `75ca6d965ab5`
passed **20/20**, with every boot on attempt 1. Raw logs and comparisons are
in `matrix-final3-retry/`.

## Open gates

- NPROC remains DIFF-FAIL at 2048 MiB: candidate CUR/MAX **8028** versus
  reference **7881**. RC/BADRC/NULLRC match.
- Reservation geometry remains different: candidate 38 regions/`0x295c7a6`
  versus reference 39/`0x4e387a6` at the matched snapshot. Image-specific
  layout effects are retained, not tuned.
- KASLR memory randomization, a live post-bootmem `alloc_low_pages` caller,
  non-qemu64 PTI/PCID variants, and the complete reservation/metadata producer
  set remain open.
- The first matrix job `537110ab9cc9` failed on a truncated flag256 capture;
  its retry `4619293b389e` also failed after stalled 2048 MiB attempts. The
  final3 clean matrix retry `75ca6d965ab5` passed 20/20. NPROC and whole
  reservation geometry, KASLR, and a live post-bootmem caller remain open.
  No push, publication, deployment, or rewrite-completion claim is made.
