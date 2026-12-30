# Early MPS integration — 2026-12-30

## Scope and source identity

Base HEAD is `4b468cdb3085b04a72c6bc189a9759d42fe1d1de`; the pinned Linux
reference is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The candidate moves the silent early MADT transition to
`f15_early_acpi_process_madt` at `setup.c:1198`, then calls the new
`f16e_parse_early_smp_config` at `setup.c:1199`.  The early MPS caller uses the
`mpparse` floating-pointer and MPC-header parsers, emits the pinned version,
OEM, product, and uppercase LAPIC diagnostics, and records the early LAPIC
address.  A missing selected MADT now reaches this path instead of panicking
before it.  The later MADT-required gate is deliberately retained while the
UP/MPS fallback is unimplemented.

## Controls and counterexample

- Normal selected-MADT boot: orderly shutdown, four present CPUs, and no MPS
  header output.  `normal.receipt`, `normal.log.gz`, and its metadata are
  preserved in `control-logs.tar.gz` with their original metadata.
- Two-MADT `acpi_apic_instance=3` control: the candidate now prints
  `Intel MultiProcessor Specification v1.4`, `MPTABLE: OEM ID: BOCHSCPU`,
  `MPTABLE: Product ID: 0.1         `, and `MPTABLE: APIC at: 0xFEE00000`.
  `header-compare.txt` is DIFF-PASS after timestamp normalization against the
  pinned reference.  The candidate then reaches the retained
  `FERRINUX-PANIC-MODEL: irq substrate madt out of model 0x0` and times out;
  `missing.receipt` and `missing.log.gz` preserve that expected open result.
  This is not a full fallback pass.

## Verification

- Workspace job `1223a5c93794`: exit 0, **2,215 passed, 0 failed, 0 ignored**;
  the single staged Rust input ID matches the raw log and index.
- Release `mpparse` tests: **4 passed**.  Target Clippy has no new warning
  count and no errors; image verification passes on
  `03dd1a9fd2af42bc64c6f7807b3c3edd656e53d3c7ada34de01b0d2d43f0670f`.
- Payload matrix job `605058075588`: exit 0, **20/20 DIFF-PASS**, all eight
  boots reached the model on attempt 1 with no model panic.  Raw comparisons,
  attempts, metadata, input identity, and logs are preserved in
  `matrix-*` and `matrix-logs.tar.gz`.

## Remaining gates

Late `acpi_process_madt` must still disable MPS when the selected MADT is
absent, the late MPS call must return, default LAPIC registration must produce
the repeated warning/stack trace, and topology/APIC selection must implement
the one-CPU UP/PIC/virtual-wire path.  Late MPC entry processing, malformed-MPC
parity, and production outgoing-CPU RCU remain open.  No topology-only
shortcut or synthetic callback is present; `smp` stays `recheck`.
