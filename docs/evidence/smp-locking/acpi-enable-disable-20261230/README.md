# ACPI enable-failure/disable lineage — 2026-12-30

Status: bounded partial unit.  The disabled i440FX PCI path is implemented
through the final PCI quirks.  The uncommitted `piix-final3` candidate extends
the disabled path through PATA/ATAPI, legacy e1000, IRQ, and i801-absent
behavior; full `pc` parity and the other SMP work remain open.  `smp` stays
active/`recheck`.

## Contract and repair

Pinned `init/main.c:1198` calls `acpi_subsystem_init()` before `rest_init()` and
CPU0/SMP bring-up.  The Rust payload called its enable window after the CPU0
and device-probe windows.  The candidate moves that call to the pinned position
and retains its result for the later `acpi_init` window.

For the observed `NoHwResponse`, the candidate emits the pinned ACPICA error and
warning, then `ACPI: Unable to enable ACPI`, and calls the x86
`disable_acpi()` operation to set `acpi_disabled`, `acpi_pci_disabled`, and
`acpi_noirq`.  Other enable outcomes retain their existing fail-loud gates.
Disabled MCFG/ECAM and `_OSI` legs are suppressed, while the independent conf1
probe still runs.

The disabled PCI continuation uses the real default root resources: I/O
`0x0000-0xffff` and the CPUID-bounded memory root, not synthetic ACPI `_CRS`
state.  It performs live conf1 device enumeration, legacy IDE BAR replacement,
PIIX4 ACPI/SMB claims, live VGA selection, BIOS `$PIR` parsing and router
selection, the default bus-resource dump, and the final passive-release/Natoma
operations.  The final operations include the real ISA `0x82` read/modify/write
and shared `pci_pci_problems` state, not just their log lines.

## Verified so far

- Workspace `RUN-disabled-pci10.log.gz`: **2,256 passed, 0 failed, 0 ignored**.
  The PCI crate has 13 probe tests and 2 PIRQ parser/selector tests; debug and
  release PCI suites, target Clippy, formatting, and `xtask verify` pass.
- Build `disabled-pci10-20261230` produced image
  `3ab31d8748df3f5b08977fd86cbc2fa2453cf4f932701f8ca7364a32e4cf78b2`;
  the raw build log and record are retained here.
- The no-MCFG `pc` differential matches the reference through default PCI
  resources, legacy IDE BARs, PIIX4 claims, VGA selection, the PIIX/ICH IRQ
  router, passive release, Natoma, and `PCI: CLS 0 bytes, default 64`.
  Rust then stops at `FERRINUX-PANIC-MODEL: level-6 device run out of model`;
  the complete reference control reaches orderly shutdown.  This is not full
  `pc` parity.
- Enabled Q35 matrix job `0d3ef364ff40` passed **20/20 DIFF-PASS**, with eight
  complete boots on attempt 1.  `matrix-disabled10-validation.log` checks every
  comparison, completion marker, metadata record, and the image hash; raw output
  is in `matrix-disabled10-logs.tar.gz`.

The selected no-MCFG comparison uses `reference-control.log`, the earlier
complete reference control from the identical probe.  Fresh reference retries
were truncated at `FERRINUX-INIT: uname ... releas`; those raw captures are
retained as `reference-truncated*.log` and are not completion evidence.

## Final PIIX/PATA candidate (uncommitted)

- Workspace job `c4ee7c64d335`: **2,265 passed, 0 failed, 0 ignored**.
- Image `f3044d5f63eae7ed47d958047079ee9cdcc3f5a71bc0b43a8d49a63515526120`
  passes `xtask verify`.
- The exact-image no-MCFG PC boot reaches `/init` with the reference PIIX
  registration, unknown secondary-slave classification, ATAPI/SCSI/CD-ROM
  sequence, legacy e1000/IRQ lines, and corrected e1000/e1000e initcall order.
- Q35 matrix job `500a69843afb`: **20/20 DIFF-PASS**.  All eight boot metadata
  records name the same image hash, and every boot completed on attempt 1.
- The earlier `28518d9f50ba` matrix is retained only as an invalid attempt:
  its metadata contains both `7c3e86ad…` and `f3044d5f…` because the shared
  image changed during that run.  It is not evidence for this candidate.

## Remaining gates

The disabled fixed-button early return and legacy serial fallback are implemented
in this candidate.  NVS registration, calibration/audit deferrals, early CPU
removal/SCI deferral, type-2 raw-NULL behavior, permanent RCU production/
migration, netlink uevent, full online/IRQ handoff, PIIX SATA variants, complete
NIC drivers and probe-error unwinding, and the other MPS/MPC/physical-map/
warning/MSI/proc and SMP gates remain open.  Evidence and earlier partial
attempts are preserved in this directory.
