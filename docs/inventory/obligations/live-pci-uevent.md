# PCI uevent and MODALIAS

Status: partially addressed; the active `smp` obligation remains **recheck**.

The normal-header PCI probe now captures subsystem vendor/device IDs after
the BARs, preserves them on config-read errors, and attaches a `PciUeventData`
record after header fixups and immediately before `device_add`. The PCI bus
uevent callback emits the pinned class, ID, subsystem, slot-name and MODALIAS
variables through the live kobject/netlink path. Non-normal header types keep
the existing fail-loud geometry gate.

Image `d56f5c5d34cd…` passes `xtask verify`, a metadata-complete 2048 MiB
`DIFF-PASS`, workspace `RUN.log.gz` (2,277 tests), and Q35 matrix job
`f50842f1d6ce` (20/20). All 40 PCI host tests pass; normalized Clippy
diagnostics match the isolated HEAD baseline. Evidence:
`docs/evidence/smp-locking/pci-uevent-20261230/README.md` and its raw records.

Still open: bridge/CardBus/IOV and other header-specific ID paths, config
read-error variants, CPU/auxiliary and multi-ID ACPI/OF MODALIAS,
devt/DEVTYPE/class/device-type variables, sysfs uevent show/store and
synthetic events, general userspace netlink socket syscalls, namespaces,
listener teardown, allocation-failure injection, and full RCU/IRQ/online,
early-timing, type-2 and other SMP gates.
