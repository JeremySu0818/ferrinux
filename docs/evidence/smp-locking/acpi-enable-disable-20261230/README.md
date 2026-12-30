# ACPI enable-failure/disable lineage — 2026-12-30

Status: bounded partial unit.  Full `pc` parity and the disabled PCI
continuation remain open; `smp` stays active/`recheck`.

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
probe still runs.  The later `acpi_init` disabled branch prints
`ACPI: Interpreter disabled.` and stops at the existing PCI-enumeration gate;
no disabled PCI output or successful continuation is invented.

## Verified so far

- Final staged workspace `RUN.log.gz`: **2,251 passed, 0 failed, 0 ignored**.
- Build job `a1c5a7d49bd7` exited 0 on image
  `b1179b49dba317486cedb28d8b958445bb62109e0070bb5e45fc90a91c59aaf2`;
  `xtask verify` passed.  Bare-target Clippy passed with the same 45-warning
  multiset as the preceding baseline.
- The no-MCFG `pc` differential matches the reference's ACPI error/warning
  sequence, CPU0 bring-up, conf1 line, and `ACPI: Interpreter disabled.` in
  order.  Rust then stops at `FERRINUX-PANIC-MODEL: pci-enumeration window out
  of model`; the reference continues to orderly shutdown.  See `compare.txt`
  and the raw `reference.log`/`rust.log` receipts.

## Payload matrix and remaining gates

Q35 matrix job `f97e30e0612b` passed **20/20 DIFF-PASS**, with eight complete
boots on attempt 1.  `matrix-validation.log` independently checks every log,
comparison, metadata record, and the image hash; raw output is in
`matrix-logs.tar.gz`.

The selected no-MCFG comparison uses `reference-control.log`, the earlier
complete reference control from the identical probe.  Fresh reference retries
were truncated at `FERRINUX-INIT: uname ... releas`; those raw captures are
retained as `reference-truncated*.log` and are not completion evidence.  The
selected ACPI/PCI sequence matches, while Rust stops at the existing
PCI-enumeration gate and the reference control reaches orderly shutdown.

Disabled PCI enumeration, the NVS registration line, calibration/audit
deferrals, early CPU removal/SCI deferral, type-2 raw-NULL behavior, permanent
RCU production/migration, netlink uevent, full online/IRQ handoff, and the other
MPS/MPC/physical-map/warning/MSI/proc and SMP gates remain open.
