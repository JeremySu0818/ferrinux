# Early ACPI notification admission

Status: partially addressed; the active `smp` obligation remains **recheck**.

The unit models ACPICA's system/device Notify list selection and the deferred
Linux `acpi_bus_notify` decision separately from CPU processor binding.  It
installs the root system-handler state after `acpi_bus_init_irq`, publishes CPU
ACPI-device attachment after the first namespace-scan pass, refreshes that
attachment when deferred notify work executes, and emits only failure `_OST`
when no device is attached.  Post-eject does not clear the ACPI device object's
attachment, preserving a later rescan/re-add path.  SCI/GPE counters are gated
on completed dispatch and queued work rather than treated as errors by
themselves.

The final candidate image is `58250b01…`.  The staged workspace log passes 2,268
tests, the final Q35 matrix job `3796b3c2e2bd` passes 20/20 DIFF-PASS, and the
stopped SMP, interpreter, root-bridge, and running remove/reinsert controls match
the pinned reference.  Normalized payload Clippy diagnostics are unchanged from
the isolated HEAD baseline.

Evidence: `docs/evidence/smp-locking/early-admission-20261230/README.md`, with
raw before/after logs, build records, matrix logs, and the isolated lint
comparison in the same directory.

Still open: the original uncontrolled early-delete probe is host-timing
sensitive; full GPE/notify/hotplug workqueue and interrupt interleaving,
device-list/local-handler notifications, actual namespace deletion and object
lifetime, production outgoing-CPU RCU, netlink uevent/MODALIAS, complete
online/IRQ handoff, MSI/proc/sysfs, type-2, and other SMP/MPS/MADT gates.  This
unit does not claim full early-boot, SMP, hot-add, RCU, non-Q35, or type-2 parity.
