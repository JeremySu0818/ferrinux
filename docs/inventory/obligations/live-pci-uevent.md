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

Error-response follow-up: the bounded `pci_setup_device` header/class read-error
path is corrected on image `40d74d63…`. Premature `-EINVAL` returns are removed
so the pinned width-specific error response reaches the unknown-header `-EIO`
decision. A gdb-forced reference read returned `PCI_SETUP_RC=-5`; the Rust
regression changed from `Err(-22)` to `Err(-5)` with matching response fields.
Workspace job `b45e41f2b551` passed 2,484 tests, and final Q35 matrix job
`f47b229325b8` passed 20/20 with no retries. Evidence:
`docs/evidence/smp-locking/pci-setup-error-20261231/`.

Still open: bridge/CardBus/IOV and other header-specific ID paths, other
configuration-read error variants, CPU/auxiliary and multi-ID ACPI/OF MODALIAS,
devt/DEVTYPE/class/device-type variables, sysfs uevent show/store and
synthetic events, general userspace netlink socket syscalls, namespaces,
listener teardown, allocation-failure injection, and full RCU/IRQ/online,
early-timing, type-2 and other SMP gates.
