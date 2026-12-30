# Adversarial review — initial processor scan and CPU3 hot-add

The claim is limited to the initial namespace-scan caller and the disabled-CPU3
fixture.  It does not claim production outgoing-CPU RCU, uevent delivery, full
scheduler/IRQ interleaving, or complete hot-add support.

A blanket call to `f13_attempt_hotadd` for every namespace CPU would incorrectly
emit hot-add events for already present CPUs.  The all-enabled control emits no
such line on either side and matches all 14 selected observations, ruling that
implementation out.  Omitting the new caller leaves the reference's CPU3 event
unmatched; the disabled control now matches all 15 selected observations,
including `ACPI: CPU3 has been hot-added`, `3 present CPUs plus 1 hotplug CPUs`,
three brought-up CPUs, and orderly shutdown.

The new caller also rejects scan errors instead of converting them to success.
The existing hot-add operation performs mapping, registration, companion binding,
and postcondition checks; this change supplies its missing production caller at
the upstream scan position rather than synthesizing the log line.

Build `1a84465a0f02`, workspace `79ae230b5f38` (2,248 tests), target Clippy, and
image verification are preserved.  The full Q35 matrix and the remaining
production RCU/uevent, scheduler/IRQ, MSI/proc, warning-trace, type-2, and other
SMP gates remain separate.
