# HPET firmware resource producer — 2027-01-02

## Implementation

Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
`acpi_parse_hpet` now allocates the real 73-byte (`0x49`) memblock extent,
initializes the inline `HPET %u` name and 1 KiB memory range, and publishes the
same record for `hpet_insert_resource` as a level-7 late initcall. The payload
uses `rust/arch/x86/kernel/hpet/src/firmware_resource.rs` and the live callers in
`rust/arch/x86/kernel/kernel-x86-64/src/main.rs`.

## Verified evidence

- Build job `ea24e90a8cfa` exited 0. Image
  `dist/ferrinux-mb1-x86_64.bin` SHA-256
  `9298ab6c4c3d3baab271fb631a8816751a8ae8db03716ab8059446bc9773a541`;
  `cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin` passed.
- Focused `x86-hpet` tests: 4 new firmware-resource tests pass in debug and
  release; the complete crate passes 19 tests. Clippy passes.
- Debug workspace job `6da5e0e51afd`: 2,782 tests pass, exit 0.
- Release workspace job `a68ec4d89fd9`: 2,782 tests pass, exit 0.
  Original logs are staged beside this README.
- Matched pinned-QEMU probe boots `df1cbe50869a` and `173aeef8dd4d` completed
  with `NPROC:done`. NPROC remains DIFF-FAIL: candidate 8028 versus reference
  7881; RC/BADRC/NULLRC match.
- `gdb-final/differential.json` records the matched live observation at 2048
  MiB: physical record `0x7ffdb600`, reservation size `0x49`, range
  `0xfed00000–0xfed003ff`, flags `0x200`, name `HPET 0`, parent/root relationship,
  and re-homed `PNP0103:00` child on both sides. Whole reservation count/total
  geometry is deliberately not tuned and remains open.
- `flag512-assessment.md` and `matrix-retry-assessment.md` preserve the transient
  early-boot failures and the successful isolated reproductions. The isolated
  `flag4096` reproduction `1fd88d604d5c` passed all four comparisons. The second
  `flag256` reproduction `66ba720fb12b` also produced a complete log and passed
  all four comparisons; the first invalid capture is retained separately.
- Clean full matrix job `3c942e235001` passed 20/20 with every boot on attempt 1;
  raw logs and comparisons are preserved in `matrix-final/`.

## Open gates

NPROC remains DIFF-FAIL at 8028 versus 7881; whole reservation geometry,
broken-HPET families, initial direct-map/metadata producers, and general
SMP/RCU/scheduler work remain open. No push, publication, or rewrite-completion
claim is made.
