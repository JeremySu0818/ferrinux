# `_PDC` vendor and capability repair — 2026-12-30

## Scope and source identity

Base HEAD is `c075a32257078ef84e886e7b178c63c2afb3d199`; the pinned Linux
reference is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The candidate corrects the x86 `_PDC` vendor gate to the pinned Intel and
Centaur vendors only, removing the incorrect Shanghai arm.  It also shares the
capability-bit computation with focused tests for EST, ACPI, HWP, MWAIT, and
`IDLE_NOMWAIT` inputs.  The payload uses the default no-override value; the
`idle=nomwait` early-option subsystem and the early namespace walk remain
separate open work.

## Counterexample and scope

The pre-fix owner was the boot CPU's vendor/capability state at
`arch_has_acpi_pdc`/`arch_acpi_set_proc_cap_bits`.  With CPUID vendor
`"  Shanghai  "`, the old Rust arm admitted `_PDC` evaluation while pinned
`arch_has_acpi_pdc` returns false.  With MWAIT present and the idle override
set to `IDLE_NOMWAIT`, the old Rust computation retained `0x0300`; pinned
`asm/acpi.h` clears `ACPI_PROC_CAP_C_C1_FFH | ACPI_PROC_CAP_C_C2C3_FFH`.
The focused regressions exercise both sides of those predicates.

The shared helper is a scoped computation from raw CPUID inputs.  It does not
claim the complete `boot_cpu_data` feature-word filtering/forced-capability
path or the Xen dom0 `xen_sanitize_proc_cap_bits` hypercall; those remain
integration obligations rather than being silently treated as parity.

## Verification

- `cargo test --locked -p acpi-parse --test processor_pdc --offline`: 3
  passed, covering buffer layout, eval gates, vendor eligibility, and
  capability bits (`focused-tests.log.gz`).
- Workspace job `cbd6db3ee1eb`: exit 0, **2,202 passed, 0 failed, 0 ignored**;
  the raw log, receipt, driver output, and all three changed Rust input IDs
  are preserved (`workspace-*.log.gz`, `workspace-job.json`, and
  `workspace-inputs.txt`).
- Release `acpi-parse` + `acpi-acpica` suites: **269 passed, 0 failed, 0
  ignored** (`release-tests.log.gz`). Host Clippy and target Clippy exited 0;
  target warnings are the existing payload diagnostics (`host-clippy.log`,
  `target-clippy.log`).
- Payload build/verify passed on image
  `f49da8262981e856fe223795a65eb4a6114188294b2e8c630760dedb79daa6c1`;
  `build-record.json`, `image.sha256`, and `verify.log.gz` are preserved.
- Payload matrix job `6688012c89c5`: exit 0, **20/20 DIFF-PASS**, eight final
  boots reached the model with no model panic. `flag512` used the permitted
  PIT retry on attempt 2; attempt 1 and all raw logs/comparisons are archived
  in `matrix-logs.tar.gz`. `matrix-validation.txt` checks every verdict,
  completion marker, image identity, and input ID.
- Direct `rustfmt --check` passes for all three changed Rust files. The full
  ACPI `cargo fmt --check` still reports pre-existing differences in unchanged
  files; `full-acpi-fmt.log.gz` and `changed-files-fmt.log` retain both outcomes.

## Remaining gates

The `IDLE_NOMWAIT` early-option path and `acpi_early_processor_set_pdc` namespace
walk are not claimed complete.  Full `boot_cpu_data` feature filtering/forced
caps and Xen dom0 sanitization also remain open.  The missing-selected-MADT
UP/MPS fallback, production outgoing-CPU XArray/SLUB RCU production, and the
other documented SMP/AML/lifetime obligations remain open; `smp` stays
`recheck`.
