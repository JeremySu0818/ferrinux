# Late MPS and UP integration — 2026-12-30 (partial)

Base HEAD is `403ebf12a9ec0192e8342d934b59c087a404e2ca`; pinned Linux is
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

This candidate extends the early MPS integration through the late missing-MADT
state transition and the first UP/IRQ consumers:

- `f15b_acpi_boot_init` emits `ACPI: No APIC-table, disabling MPS`, clears
  `smp_found_config`, and continues through the shared FADT/HPET tail.
- Early MPS LAPIC registration performs the boot-APIC ID read and first
  topology registration; the later topology pass reuses it instead of
  duplicating it.
- With no selected MADT, firmware MADT enumeration is skipped and
  `restrict_to_up` selects one possible CPU. `acpi_topology` returns `(1,1)`
  only after that late disable.
- The non-ACPI IRQ2 cascade now performs the pinned `request_irq` through the
  existing first-action machinery after the legacy PIC bindings.

The normal selected-MADT control still reaches orderly shutdown with four
CPUs and no MPS output. The missing-instance control now prints the MPS header,
MPS-disable line, HPET line, and `Allowing 1 present CPUs plus 0 hotplug CPUs`,
then stops at `FERRINUX-PANIC-MODEL: boot window verification failed`. This is
an expected partial result, not fallback acceptance. Raw late, UP, and cascade
attempt logs and the current control logs are preserved in `attempts.tar.gz`
and `control-logs.tar.gz`.

- Workspace job `f7696ca3fac2`: exit 0, **2,215 passed, 0 failed, 0 ignored**;
  the single staged Rust input ID matches the raw log and index.  Release
  `mpparse` tests pass 4/4, target Clippy has no new warning count, and image
  verification passes on `0331dff46aaf74524cbe8b44e8b08e680c94ec5c7d5bd50e128c991063984021`.
- Normal payload matrix job `e3f2b75d2fcc`: exit 0, **20/20 DIFF-PASS**, all
  eight boots reached the model on attempt 1 with no model panic.  Raw
  comparisons, attempts, metadata, input identity, and logs are preserved in
  `matrix-*` and `matrix-logs.tar.gz`.  The normal matrix does not exercise
  the missing-instance fixture.

Remaining gates: migrate fixed four-CPU geometry consumers to live topology,
implement PIC/virtual-wire and `APIC_VIRTUAL_WIRE_NO_CONFIG` routing, perform
late default LAPIC registration with the repeated WARN stack traces, and finish
late MPC entry/malformed-input handling and production RCU. No gate is weakened
and no synthetic callback or topology-only completion claim is made.
