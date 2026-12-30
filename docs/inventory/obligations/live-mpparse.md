# MPS parser and missing-MADT obligations

Status: partially addressed; the active `smp` obligation remains **recheck**.

The `rust/arch/x86/kernel/mpparse` crate provides the pinned 16-byte
floating-pointer parser and an allocation-free MPC header/entry model.  The
live `f16e_smp_scan_config` caller uses the floating-pointer parser, preserving
the scan's signature/length/checksum/specification order and reservation
behavior.  The early `f16e_parse_early_smp_config` caller now uses the MPC
header parser at `setup.c:1199`; its normal and missing-instance controls and
header differential are in `docs/evidence/smp-locking/mps-early-20261230/`.
The partial late candidate also clears MPS on a missing selected MADT, reuses
early boot-APIC registration, selects one-CPU UP topology, and performs the
IRQ2 cascade request; its current blocker is fixed four-CPU geometry/PIC
handling in `docs/evidence/smp-locking/mps-late-20261230/`.
Four focused host tests pass in debug and release.  Workspace jobs
`ef4aa624017f`, `1223a5c93794`, and `f7696ca3fac2` each pass 2,215 tests;
matrices `04de7cf77ab5`, `605058075588`, and `e3f2b75d2fcc` each pass 20/20.
Evidence: `docs/evidence/smp-locking/mps-parser-20261230/`,
`docs/evidence/smp-locking/mps-early-20261230/`, and
`docs/evidence/smp-locking/mps-late-20261230/`.

The following remain open:

1. Connect the MPC entry iterator to the real late
   `mpparse_get_smp_config` / `smp_read_mpc` caller at `setup.c:1241-1242`,
   including processor registration, bus/IOAPIC/IRQ ownership,
   default-configuration handling, and failure cleanup.  The early header
   caller, late MPS disable, early boot-APIC registration, UP topology, and
   IRQ2 cascade are partial implementations; the complete late state machine
   is not.
2. Implement the missing-selected-MADT UP/MPS fallback and its repeated
   `register_lapic_address` and topology warnings.  The two-MADT
   `acpi_apic_instance=3` counterexample now reaches one-CPU topology but still
   stops at fixed four-CPU boot-window geometry and PIC/virtual-wire gates; a
   one-CPU shortcut is not parity.
3. Differential-test malformed MPC extents and unknown entries.  The current
   bounded errors are deliberate safe-boundary behavior, not a claim of C
   out-of-bounds/read/dump parity.
4. Establish a real production outgoing-CPU XArray/SLUB `call_rcu` producer;
   no synthetic callback or host-only probe closes that gate.

The normal payload matrix does not exercise items 1–4.
