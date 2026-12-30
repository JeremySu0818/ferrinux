# Early ACPI notification ingress — 2026-12-30

Status: candidate rejected and reverted.  No parity or closure claim is made.

## Contract and counterexample

Pinned ACPICA ignores `Notify` when neither a global nor a local handler exists
(`drivers/acpi/acpica/evmisc.c:92-115`).  The root system handler is installed by
`acpi_bus_init` after `acpi_bus_init_irq` (`drivers/acpi/bus.c:1434-1447`), and
`acpi_bus_notify` additionally requires an attached `acpi_device` before it can
schedule hotplug work (`drivers/acpi/bus.c:621-628`).  CPU `acpi_device` objects
are published by the namespace scan (`drivers/acpi/scan.c:1931-1977`,
`:2181-2247`).  The processor driver's local handler is a separate device-list
mechanism (`drivers/acpi/processor_driver.c:150-177`).

The Rust ingress previously queued CPU notifications without those conditions.
The disposable early probe deletes CPU1 immediately after the SMP bring-up
marker, before the namespace scan.  The pinned reference retains possible,
present, and online masks at `0x7` and CPU1 present; the pre-fix Rust candidate
changes present/online to `0x5` and reaches an ACPI model panic.  The pre-fix
raw streams are in `../offline-log-20261230/early-masks-*`.

The candidate tracks root system-handler installation and per-CPU ACPI-device
publication separately from processor binding.  System notifications are
ignored until both conditions hold; device-list handler state remains a separate
open obligation.  The prediction is unchanged early masks and no model panic,
with the existing post-scan running remove/reinsert path preserved.

## Rejected candidate result

Build job `82374b997982` produced image
`afc8b62aed7a586cb4cbef39b05c9beb4633219975d0bb4e2546c9c9ec55b0ae`, but the
candidate is rejected.  The early mask probe left all masks at `0x7`, yet Rust
still reached `FERRINUX-PANIC-MODEL: acpi events gpe-signal out of model 0x0`;
the pre-existing GPE endstate gate was not weakened.  The post-init re-add also
regressed: Rust stayed at present/online `0x5` and omitted the hot-add message,
because the new publication bit was cleared during eject and not restored.
Raw rejected streams and `ingress-attempt.diff` are preserved here.  The early
GPE also increments `gpe_signal_count` and trips the existing golden endstate
gates, so this probe is outside the pinned no-GPE boot domain; a follow-up must
model GPE dispatch/deferral and re-add publication together rather than only
filtering `Notify`.  The uncommitted ingress patch was reverted; the committed
offline-logging unit and its early-hotplug blocker remain unchanged.  `smp`
stays active/`recheck`.
