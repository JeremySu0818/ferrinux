# MPS parsing primitives — 2026-12-30

## Scope and source identity

Base HEAD is `a5b3848e5af5ad524ecc2da18d01a27862450638`; the pinned Linux
reference is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The new `rust/arch/x86/kernel/mpparse` crate mirrors the pinned
`mpf_intel`, `mpc_table`, and configuration-entry layouts from
`arch/x86/include/asm/mpspec_def.h` and the validation order in
`arch/x86/kernel/mpparse.c`.  The existing live `f16e_smp_scan_config` caller
now uses `MpfIntel::parse` for the 16-byte floating-pointer predicate.  The
crate also contains an allocation-free MPC header parser and bounded entry
iterator for the next early/late integration step.

## Independent counterexample and oracle

A disposable QEMU dump of the pinned reference with two MADTs and
`acpi_apic_instance=3` contains `_MP_` at `0xf66c0` and a 208-byte `PCMP`
table at `0xf66d0`.  The independent C oracle in `mps-oracle.c` decodes the
header and all 19 entries; `oracle.txt.gz` and the raw `bios-0xf6000.bin`
retain the input and observations.  The reference log is preserved as
`reference.log.gz`.

The Rust regressions cover both floating-pointer specifications, signature,
length, checksum, specification and LAPIC failures, the actual Q35 header,
all processor/bus/IOAPIC/INTSRC/LINTSRC entries, and bounded unknown or
truncated entries.  They do not assert a malformed-MPC Linux differential.

## Verification

- `cargo test -p mpparse --offline`: **4 passed**; the release run also passes
  4/4.  Host Clippy is clean.
- Workspace job `ef4aa624017f`: exit 0, **2,215 passed, 0 failed, 0 ignored**.
  The raw log and all nine staged Rust input IDs match the index;
  `workspace-job.json`, `workspace.log.gz`, and `workspace-inputs.txt` are
  preserved.
- Target x86_64 Clippy completed with the existing payload warnings and no
  new error.  `verify.log.gz` records successful image verification.
- Payload build/verify passed on image
  `095f921eaee53dff8d8a1dd9b8f64089f840cef0d69ca5394a56a19494f0efa0`;
  `build-record.json` and `image.sha256` are retained.
- Matrix job `04de7cf77ab5`: exit 0, **20/20 DIFF-PASS**.  All eight boots
  reached the model on attempt 1 with completion markers and no model panic.
  `matrix-validation.txt`, `matrix-comparisons.txt`, `matrix-attempts.txt`,
  and `matrix-logs.tar.gz` preserve the checks and raw logs.

## Remaining gates

The MPC header/entry iterator is **not yet connected** to the pinned early
or late `mpparse_get_smp_config` callers.  The missing-selected-MADT UP/MPS
fallback, repeated LAPIC warning/stack trace, and production outgoing-CPU
RCU remain open; the normal matrix does not exercise those cases.  Malformed
MPC extents and unknown-entry error/logging behavior remain a bounded model,
not claimed C parity.  No topology-only shortcut or synthetic callback is
present, and `smp` stays `recheck`.
