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

BAR-sizing follow-up: the bounded `__pci_size_bars` error path is corrected on
image `75f8060a…`. Read/write errors no longer skip mask/read/restore; the
wrapper's width-specific error response is preserved. A gdb-forced reference
BAR read returned `PCI_SETUP_RC=0` after the expected writes, and the Rust
regression changed the size from `0` to `0xffffffff`. Workspace job
`c411321a515b` passed 2,485 tests, and final Q35 matrix job `6c61cdb67d1e`
passed 20/20 with no retries. Evidence:
`docs/evidence/smp-locking/pci-bar-sizing-error-20261231/`.

Command-decode follow-up: the bounded `pci_read_bases` `PCI_COMMAND` read-error
path is corrected on image `adc4d57a…`. The pinned gdb probe observed the
`0xfffc` decode-disable and `0xffff` restore writes with `PCI_SETUP_RC=0`; the
Rust regression observes the same writes and retains its pre-fix empty-write
failure. Workspace job `0740fb64db8d` passed 2,486 tests, and final Q35 matrix
job `6c3ab71b8a7a` passed 20/20 with no retries. Evidence:
`docs/evidence/smp-locking/pci-command-error-20261231/`.

Still open: bridge/CardBus/IOV and other header-specific ID paths, other
configuration-read error variants, CPU/auxiliary and multi-ID ACPI/OF MODALIAS,
devt/DEVTYPE/class/device-type variables, sysfs uevent show/store and
synthetic events, general userspace netlink socket syscalls, namespaces,
listener teardown, allocation-failure injection, and full RCU/IRQ/online,
early-timing, type-2 and other SMP gates.
