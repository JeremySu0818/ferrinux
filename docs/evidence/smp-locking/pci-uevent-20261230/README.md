# PCI uevent and MODALIAS — 2026-12-30

Status: **partial unit**. The active `smp` obligation remains `recheck`.
This is a normal-header PCI milestone, not complete PCI, CPU, auxiliary,
userspace-netlink, RCU/IRQ/online, or type-2 parity.

## Contract and mismatch

Pinned `pci_uevent` (`drivers/pci/pci-driver.c:1611-1641`) emits
`PCI_CLASS`, `PCI_ID`, `PCI_SUBSYS_ID`, `PCI_SLOT_NAME`, and the formatted
`MODALIAS=pci:v...d...sv...sd...bc...sc...i...` variables. The normal-header
probe reads subsystem IDs after the BARs (`drivers/pci/probe.c:2113-2121`)
and ignores config-read errors. The previous Rust PCI bus had no uevent
callback, so a group-1 listener could not observe these variables.

The implementation captures the normal-header fields in `PciDevRec`, carries
an explicit `PciUeventData` record in the device model, and attaches it only
after header fixups and immediately before `device_add`. This preserves the
final class/ID/slot record instead of a pre-fixup snapshot. Non-normal header
types retain the existing fail-loud geometry gate; no bridge/CardBus/IOV
values are invented.

## Verified results

- All 40 PCI host tests pass, including explicit nonzero subsystem-ID capture
  and a live `kobject_uevent` payload check with exact class, ID, subsystem,
  slot, and MODALIAS bytes. The fixture's unprogrammed subsystem registers
  correctly produce uppercase `FFFF` values.
- `RUN.log.gz`: exit 0, **2,277 passed**. Its four staged Rust entries exactly
  match the final index; no unstaged Rust changes were present.
- Image `d56f5c5d34cd09f0e89ad62f88c57e5a9a9740f4261463dce2bc4513c15d460c`;
  payload `895917eb804ff7581287d280e798ad390fdbadfa52b0f55867dea84c063675a4`.
  `xtask verify` passed, and the metadata-complete 2048 MiB golden comparison
  is `DIFF-PASS` (`boot.log` and `.meta`).
- Q35 matrix job `f50842f1d6ce`: exit 0, **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no model panic; every metadata record
  names the image. Raw evidence is in `matrix/`.
- Normalized Clippy multisets match the isolated HEAD `316989c8` baseline:
  PCI 2/2, drivers-base 0/0, payload 44/44. See `clippy-comparison.txt`.

## Remaining gates

Bridge, CardBus, IOV and other header-specific subsystem-ID paths, config
read-error variants, CPU CPUID-derived MODALIAS, auxiliary-device production,
multi-ID ACPI/OF aliases, devt/DEVTYPE/class/device-type variables, sysfs
uevent reads and synthetic events, general userspace netlink socket syscalls,
namespaces and listener teardown, allocation-failure injection, and the
existing full RCU/IRQ/online/early-timing/type-2 and other SMP gates remain
open.
