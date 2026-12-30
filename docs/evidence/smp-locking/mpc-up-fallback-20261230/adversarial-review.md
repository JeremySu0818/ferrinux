# Adversarial review — UP fallback and virtual wire

The candidate's claim is limited to matching the pinned mode selection, disabled
IO-APIC count transition, and UP-clamped topology after an MPC error.

Wrong implementations considered:

- Treating every `!smp_found_config` case as `APIC_VIRTUAL_WIRE_NO_CONFIG`:
  this would print the wrong mode and disable SMP when ACPI supplied a LAPIC;
  the pinned code selects `APIC_VIRTUAL_WIRE` instead.
- Keeping symmetric I/O whenever `acpi_lapic` is true: this misses the virtual
  wire announcement and the skipped-IO-APIC remapping leg.
- Leaving `nr_ioapics` nonzero after `disable_ioapic_support`: later timer and
  vector consumers would incorrectly take the IO-APIC path; C clears the count.
- Comparing the UP-clamped `nr_cpu_ids` with every usable MADT entry: this
  rejects the valid one-CPU fallback; the census must happen after the clamp or
  be bypassed for the UP topology.
- Removing the endstate checks: the candidate instead derives clamped counts
  and live domain widths and checks the actual possible/present masks and
  `nr_cpu_ids`/`total_cpus` state.

The pre-fix logs preserve each failure.  Final build `03a65c594987`, workspace
`010b148fb813`, matrix `98fb5105c19c`, and local commit `2cd7fc45` are
recorded; the type-2 raw NULL-dereference mismatch and other SMP/UP gates
remain open.
