# Duplicate-MADT and `acpi_apic_instance` — 2026-12-30

## Scope and source identity

Base HEAD is `99f33ec6bc4fda77b669a55b1a95b202863232ea`; the pinned Linux
reference is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The candidate adds the pinned early `acpi_apic_instance` parser and notice,
ACPICA instance-aware table lookup, and the post-initrd-scan
`check_multiple_madt()` probe.  It preserves signed values, base-0 radix
handling, malformed-option warnings, and the exact duplicate-MADT diagnostics.
The early notice is emitted before the NX/APIC reports; the duplicate probe is
emitted after the initrd scan and before NUMA output.

## Counterexample and verified differentials

A disposable archive contains a second MADT with a distinct OEM identity and
LAPIC_NMI `lint[0x2]`.  With `acpi_apic_instance=2`, the pre-fix Rust path
ignored the parameter and used `lint[0x1]`, while pinned Linux printed the
early notice and duplicate warnings and selected the second table.  The raw
pre-fix logs and normalized diff are `before-*` and `before-compare.txt`.

The revised payload matches the pinned early notice, both duplicate warnings,
second-table install, and `lint[0x2]`.  `acpi-window.txt` is DIFF-PASS after
timestamp normalization; `acpi-window-tsc.txt` retains the initial report whose
only difference was the host-measured TSC frequency.  Default and malformed
controls also match, including `Malformed early option
'acpi_apic_instance'`.  A single-MADT instance-2 control confirms that the
post-scan probe resets to the first table without a duplicate warning.  Raw
logs and metadata are retained for all controls.

## Host and build verification

- `cargo test -p acpi-parse --test initrd_scan --offline`: 5 passed, covering
  signed/radix/newline parsing, boundaries, instance selection, and the earlier
  initrd scan cases.
- Release `acpi-parse` and `acpi-acpica` suites passed; host and target Clippy
  completed with the existing payload warnings.
- Workspace job `018da2c49eef` passed **2,201 tests**, zero failures and zero
  ignored cases.  Its three changed Rust input IDs match `workspace-inputs.txt`;
  the raw log, receipt, and driver log are retained.
- Payload build/verify passed on image
  `cd93a5b3398dcc8912eeb3aa46a3061d9932200861bad827b548eea63fd5b3e0`;
  `build-record.json` and `image.sha256` are retained.

## Open missing-selected-MADT fallback

With two MADTs and `acpi_apic_instance=3`, pinned Linux preserves instance 3
in the duplicate warning and then continues through its UP/MPS fallback: it
prints `APIC: ACPI MADT or MP tables are not detected`, reduces topology to one
CPU, and reaches orderly shutdown.  The candidate still reaches the existing
MADT-required fail-loud gate and times out.  `missing-instance.txt` and the
`missing-*` raw logs preserve this distinction.  **This is not a passing
full-domain result and remains an open obligation.**

## Normal payload matrix

Matrix job `92a69727d62d` passed with exit 0: **20/20 DIFF-PASS** on image
`cd93a5b3398dcc8912eeb3aa46a3061d9932200861bad827b548eea63fd5b3e0`.
All eight boots completed on attempt 1 with `qemu_exit=99`, no panic/model
sentinel, and no W+X pages.  The raw matrix, archive, receipt, input IDs, and
audit are in `matrix/` and `matrix-audit.txt`.  The normal matrix does not
exercise the duplicate or missing-instance fixtures and does not close the
fallback obligation.
