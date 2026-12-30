# MPS parser and missing-MADT obligations

Status: partially addressed; the active `smp` obligation remains **recheck**.

The `rust/arch/x86/kernel/mpparse` crate provides the pinned 16-byte
floating-pointer parser and an allocation-free MPC header/entry model.  The
live `f16e_smp_scan_config` caller uses the floating-pointer parser, preserving
the scan's signature/length/checksum/specification order and reservation
behavior.  The early `f16e_parse_early_smp_config` caller now uses the MPC
header parser at `setup.c:1199`; its normal and missing-instance controls and
header differential are in `docs/evidence/smp-locking/mps-early-20261230/`.
The current candidate also clears MPS on a missing selected MADT, reuses
early boot-APIC registration, selects one-CPU UP topology, performs the IRQ2
cascade request, and implements PIC SCI/GSI registration, PIC resource and
legacy-IRQ paths, live `_PIC`/`_PRT` evaluation, and dynamic IRQ/MSI
allocation.  The missing-instance and normal controls reach orderly shutdown;
the missing control now has one-CPU UP topology and the reference link/ATA
IRQ values, but repeated LAPIC/topology warnings and full log parity remain
open.  Workspace `workspace-final2-20261230.log.gz` passed 2,228 tests, and
final build job `c316a2aff578` verified image `abd8dcaf…`.  Final3 matrix job
`661839538a6a` passed 20/20 on that image with complete raw logs; its evidence
is in `final3-matrix/`.  The truncated final2 capture and successful diagnostic
are preserved separately.  The earlier normal matrix `6233e905e08c` is pre-fix
evidence in `pinned-matrix/`.  Invalid QEMU 11.2
attempt `6b5507f1b41e` is preserved separately and is not a result.
Earlier parser/early/late evidence remains under
`docs/evidence/smp-locking/mps-parser-20261230/`,
`docs/evidence/smp-locking/mps-early-20261230/`, and
`docs/evidence/smp-locking/mps-late-20261230/`; current evidence is in
`docs/evidence/smp-locking/mps-pic-20261230/`.

The following remain open:

1. Connect the MPC entry iterator to the real late
   `mpparse_get_smp_config` / `smp_read_mpc` caller at `setup.c:1241-1242`,
   including processor registration, bus/IOAPIC/IRQ ownership,
   default-configuration handling, and failure cleanup.  The early header
   caller, late MPS disable, early boot-APIC registration, UP topology, and
   IRQ2 cascade are partial implementations; the complete late state machine
   is not.
2. Implement the missing-selected-MADT UP/MPS fallback's repeated
   `register_lapic_address` and topology warnings, and complete full MSI and
   proc/sysfs verification.  The two-MADT `acpi_apic_instance=3`
   counterexample was observed reaching one-CPU UP/PIC boot and reference
   link/ATA IRQ values, but its fresh raw-log differential, repeated warnings,
   full interrupt-table parity, and remaining lifetime gates are not closed;
   a one-CPU shortcut is not parity.  The link descriptor flag decoding,
   nonzero `_PRT` SourceIndex handling, persistent penalty state, diagnostic
   ordering, and runtime named-integer writes are implemented and host-tested;
   their replacement full payload matrix passed with complete raw logs.
3. Differential-test malformed MPC extents and unknown entries.  The current
   bounded errors are deliberate safe-boundary behavior, not a claim of C
   out-of-bounds/read/dump parity.
4. Establish a real production outgoing-CPU XArray/SLUB `call_rcu` producer;
   no synthetic callback or host-only probe closes that gate.

The normal payload matrix does not exercise items 1–4.
