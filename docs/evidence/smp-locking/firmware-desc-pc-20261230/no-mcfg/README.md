# Non-Q35 no-MCFG device-probe candidate — 2026-12-30

Status: partial no-MCFG candidate.  The direct type-1 line now matches, but the
ACPI enable-failure/disable lineage remains open.  No full `pc` parity claim is
made, and the existing out-of-model gates remain intact.

## Contract and counterexample

The `pc` reference has six initial descriptors and no MCFG table.  Its
`pci_arch_init` still performs the real conf1 probe and prints
`PCI: Using configuration type 1 for base access`; it emits no ECAM records and
continues to orderly shutdown.  The pre-fix Rust payload instead treats a missing
MCFG as `device-probe window out of model` and also cannot distinguish an absent
table from a present table with zero entries.

The candidate passes `Option<&[McfgEntry]>` through `ArchInit` and
`pci_mmcfg_early_init`: `None` skips `acpi_table_parse`, while `Some(&[])` keeps
the present-empty `McfgNoEntries` leg.  The payload renderer and end-state checks
have separate absent-MCFG branches for one direct type-1 print, no ECAM regions,
`raw_pci_ext_ops == None`, and `pcibios_last_bus == -1`.  Q35's existing
three-print path and MCFG validation are unchanged.

## Verification

- Build job `2ef604434591` exited 0 on image
  `765958b3058a31d5d8173d69ff6bf82ad873e1b12afef881d06965bedd6eafae`.
- Workspace job `b9b285d86524` exited 0: **2249 passed, 0 failed, 0 ignored**,
  with all four staged Rust inputs identified in `workspace-inputs.txt`.
- The new host regression and all PCI crate tests pass; PCI and kernel-target
  Clippy also pass.  `xtask verify` passed (`verify.log`).
- The relocated-MPC `pc` probe now emits the direct type-1 line and no ECAM
  records on both kernels.  Rust then stops at the separate
  `acpi events enable-fail out of model 0x2`; the reference disables ACPI and
  continues.  Raw receipts are in `reference/`, `rust/`, and `compare.txt`.
- Fresh Q35 matrix job `084e53887b3d` exited 0 with **20/20 DIFF-PASS**.  All
  eight boots completed on attempt 1 with no model panic, offline, or hot-add
  message; raw output is in `matrix-final/`, with `matrix-driver.log`,
  `matrix-job.json`, and `matrix-inputs.txt`.  The ACPI enable-failure /
  disable lineage and all other SMP gates remain open; `smp` remains
  active/`recheck`.
