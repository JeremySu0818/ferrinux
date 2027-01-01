# Early firmware memory-map producer — 2027-01-01

## Scope and result

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`cd48cc4d2e4afeb06a38b47ddb8ba4d0a0d0aa4d`.

This bounded unit preserves the pre-trim `e820_table_kexec` copy and implements
the firmware-map leg of `e820__reserve_resources`: one zeroed, 104-byte
`firmware_map_entry` is allocated from memblock for each kexec E820 entry,
initialized with its range/type and kobject state, and appended to the intrusive
`map_entries` list. The separate E820 resource array/tree transition is not
claimed.

## Verified evidence

- `workspace-final2.log.gz`: **2712 passed, 0 failed**, exit 0. Its header
  includes all eight staged Rust inputs, including the new `firmware-memmap`
  crate. Earlier incomplete-input and pre-lint logs are retained in
  `superseded/` and are not proof for this unit.
- `workspace-release-final.log` and `.meta`: **2712 passed, 0 failed across 434
  result rows**, exit 0.
- `payload-build-record.json`: image
  `d7b1145e85ffe2df3916979f63d3784263d54f367538f4430c6f421ab90dd69a`
  passes `xtask verify`.
- `geometry-gdb.log`: the live registry at the NPROC snapshot reports
  `MAP_COUNT=9`, `MAP_FAILED=0`, `KEXEC_NR=9`, and `RESERVED_REGIONS=36`.
  Every entry has the expected range/type and initialized kobject state. This
  is an intentional GDB diagnostic capture, not a boot-pass claim; its job
  exited 4 when GDB killed the stopped guest.
- `nproc-differential.txt`: reference `CUR=MAX=7881`, candidate `CUR=MAX=8028`;
  `RC=0`, `BADRC=-22`, and `NULLRC=-14` match. The initial NPROC geometry remains
  **DIFF-FAIL**, despite the new entries being present.
- `cargo fmt --check -p firmware-memmap -p e820` and
  `cargo clippy --locked -p firmware-memmap -p e820 --all-targets` pass.
  Payload formatting retains only the five pre-existing baseline hunks.

## Remaining gates

The E820 resource array and resource-tree insertion, full `WARN_ON` stack
rendering for per-entry allocation failure, complete per-CPU variable set,
scheduler context switches/migration, real SMP/RCU callers, and NPROC geometry
remain open. The unchanged NPROC value is not a parity claim, and no full
firmware sysfs or Ferrinux acceptance is claimed.
