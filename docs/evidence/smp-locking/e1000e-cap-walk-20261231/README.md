# e1000e PCIe Capability Walk & NLW Bitfield Fix (`e1000e-cap-walk-20261231`)

## Upstream Contract (Pinned Linux `v7.3.9` @ `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`)

- `drivers/pci/pci.c:429-471` (`__pci_bus_find_cap_start`, `pci_find_capability`)
  and `drivers/pci/pci.h:19,139-171` (`PCI_FIND_CAP_TTL = 48`, `PCI_FIND_NEXT_CAP`):
  - Require `PCI_STATUS` (`0x06`) bit `PCI_STATUS_CAP_LIST` (`0x10`).
  - Read initial capability pointer at `PCI_CAPABILITY_LIST` (`0x34`).
  - Bound traversal by `PCI_FIND_CAP_TTL` (`48`) iterations, stop if
    `pos < PCI_STD_HEADER_SIZEOF` (`64`), align down with `pos &= !3`, and stop
    on `id == 0xff`.
- `include/uapi/linux/pci_regs.h:585,590` and
  `drivers/net/ethernet/intel/e1000e/mac.c:26-28` (`e1000e_get_bus_info_pcie`):
  - `PCI_EXP_LNKSTA_NLW = 0x03f0` (bits `[9:4]`), `PCI_EXP_LNKSTA_NLW_SHIFT = 4`.
  - Negotiated link width is `FIELD_GET(PCI_EXP_LNKSTA_NLW, lnksta)`, matching
    `enum e1000_bus_width` (`hw.h:194-199`, `e1000_bus_width_pcie_x4 = 4`).

## Defects Fixed

1. `PCI_EXP_LNKSTA_NLW` (`rust/drivers/net/ethernet/intel/src/lib.rs:53`) was
   defined as `0xff` and returned unshifted (`lnksta & 0xff`), conflating
   `PCI_EXP_LNKSTA_CLS` (bits `[3:0]`) with `NLW` (bits `[9:4]`): a real x4
   2.5GT/s link (`0x0041`) decoded as `65` and printed `Width x1` instead of
   `Width x4`, while a real x1 2.5GT/s link (`0x0011`) decoded as `17`.
2. `pcie_link_width` (`rust/drivers/net/ethernet/intel/src/lib.rs:372-396`) did
   not check `PCI_STATUS_CAP_LIST`, ignored the config-read return code on
   offset `0x34`, did not stop on `off < 0x40` or `id == 0xff`, did not mask
   `off &= !3`, and only detected a 1-node self-loop (`next == off`), looping
   infinitely on any 2-node capability cycle.

## Verification Evidence

- Base HEAD: `b96e39de6016b4a14af86dfece9435d900772f38`
- Red reproduction (`red.log` inside `build-and-unit-logs.tar.gz`):
  `pcie_link_width_enforces_pci_cap_walk_and_nlw_field` failed before the fix
  (`left: Err(-19), right: Ok(4)` on aligned pointer `0x73` with `LNKSTA=0x0041`).
- Green crate checks (`clippy.log`, `test-debug.log`, `test-release.log` inside
  `build-and-unit-logs.tar.gz`):
  - `rustfmt --check rust/drivers/net/ethernet/intel/src/lib.rs rust/drivers/net/ethernet/intel/tests/intel_init.rs`
  - `cargo clippy --manifest-path rust/Cargo.toml --locked -p drivers-net-intel --tests -- -D warnings`
  - `cargo test --manifest-path rust/Cargo.toml --locked -p drivers-net-intel`: 8/8 passed (debug & release), including x1/x4/x16 decoding, x4 probe output, `PCI_STATUS_CAP_LIST`, read errors, `< 0x40` header guard, `0xff` termination, and 2-node cycle TTL termination.
- Build & image verification (`build-355c77b82458.json.gz`,
  `dist/build-record-e1000e-cap-walk-20261231.json`, `build.log` in tarball):
  - Candidate image SHA-256: `9efe30a29c9774152d6f77c460bec95dd3f346ec4cfa19985fedf4df26cb8278`
- Workspace exercise (`workspace-8ebf6766f9c2.json.gz`, `workspace.log.gz`,
  `exercise.log` in tarball): 2,613 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`matrix-8f59759f8b8c.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries),
  exercising live QEMU Q35 82574L PCIe capability traversal and link-width decode.

## Remaining Gaps

- CardBus capability list start (`0x14`), PCIe link speed formatting beyond
  `2.5GT/s`, EEPROM PBA reads, and full NIC TX/RX/IRQ paths remain open.
