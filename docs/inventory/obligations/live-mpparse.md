# MPS parser and missing-MADT obligations

Status: partially addressed; the active `smp` obligation remains **recheck**.

The `rust/arch/x86/kernel/mpparse` crate now provides the pinned 16-byte
floating-pointer parser and an allocation-free MPC header/entry model.  The
live `f16e_smp_scan_config` caller uses the floating-pointer parser, preserving
the scan's signature/length/checksum/specification order and reservation
behavior.  Four focused host tests pass in debug and release, workspace job
`ef4aa624017f` passes 2,215 tests, and matrix job `04de7cf77ab5` passes 20/20
on image `095f921e…`.  Evidence:
`docs/evidence/smp-locking/mps-parser-20261230/`.

The following remain open:

1. Connect the MPC header and entry iterator to the real early and late
   `mpparse_get_smp_config` / `smp_read_mpc` callers at `setup.c:1198-1199`
   and `setup.c:1241-1242`, including processor registration, bus/IOAPIC/IRQ
   ownership, default-configuration handling, and failure cleanup.
2. Implement the missing-selected-MADT UP/MPS fallback and its repeated
   `register_lapic_address` and topology warnings.  The two-MADT
   `acpi_apic_instance=3` counterexample remains open; a one-CPU shortcut is
   not parity.
3. Differential-test malformed MPC extents and unknown entries.  The current
   bounded errors are deliberate safe-boundary behavior, not a claim of C
   out-of-bounds/read/dump parity.
4. Establish a real production outgoing-CPU XArray/SLUB `call_rcu` producer;
   no synthetic callback or host-only probe closes that gate.

The normal payload matrix does not exercise items 1–4.
