# Production uevent environment and MODALIAS transport

Status: partially addressed; the active `smp` obligation remains **recheck**.

The live kobject path now builds the pinned environment and raw
`action@devpath\0` payload, including default and kset-specific variables,
sequence numbering, UNBIND MODALIAS removal, and an optional netlink
broadcast transport. Device subsystem/DRIVER selection and platform
fallback/single-HID ACPI MODALIAS are connected through real device ADD,
BIND and UNBIND callers. NETLINK_KOBJECT_UEVENT socket state, group-1
listener queues, and the fourth postcore `kobject_uevent_init` cell are
present; PF_NETLINK registration uses the real SocketCore producer.

Final image `ed25dcae…` passes `xtask verify`, a metadata-complete
2048 MiB `DIFF-PASS`, workspace `RUN-final2.log.gz` (2,275 tests), and final
Q35 matrix job `08788e927025` (20/20). Normalized Clippy diagnostics match
the isolated HEAD baseline. Evidence:
`docs/evidence/smp-locking/uevent-netlink-20261230/README.md` and its raw
workspace, boot, matrix, build and lint records.

Still open: CPU/PCI/auxiliary MODALIAS, multi-ID ACPI/OF aliases,
devt/DEVTYPE/class/device-type variables, sysfs uevent show/store and
synthetic events, general userspace netlink socket syscalls, namespaces,
listener teardown, allocation-failure injection, initcall-blacklist
variants, and full RCU/IRQ/online/early-timing/type-2 and other SMP gates.
This unit does not claim complete userspace netlink or system-wide MODALIAS
parity.

## CPU MODALIAS producer blocker

The payload has CPUID leaf readers, but no complete `x86_capability` array or
canonicalization path. A correct CPU MODALIAS producer must cover the direct
CPUID leaves, scattered and speculation features, vendor `c_init`, dependency
filtering, forced capabilities, and the SMP common-mask reduction. Do not
hard-code a QEMU string or emit a raw partial bitmap. The next required input
is a reviewed capability producer and canonicalization path, followed by a
reference MODALIAS differential through the live CPU uevent caller.
