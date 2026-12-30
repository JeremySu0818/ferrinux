# Idle boot-override repair — 2026-12-30

## Scope and source identity

Base HEAD is `c82418499c482d4efb23cd3161121a92de306d7a`; the pinned Linux
reference is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The candidate adds the shared `kernel-idle` state machine and an ordered early
parser for unquoted, space-separated `idle=` and `acpi_apic_instance` tokens.
Quoted `next_arg` forms and hyphen/underscore name equivalence remain open.
It preserves the pinned values
`NO_OVERRIDE=0`, `HALT=1`, `NOMWAIT=2`, and `POLL=3`, including repeated
`idle=poll` counter increments and malformed-option state preservation.  The
`_PDC` caller reads the live override, and the `_CST` model no longer confuses
`NOMWAIT` with `POLL`.

## Counterexample

Before the fix, `processor_cst.rs` defined `IDLE_NOMWAIT` as 3.  With a C1
fixed-hardware state and a failed FFH probe, overrides `(2, 3)` produced
`(FFH, HLT)` instead of the pinned `(HLT, FFH)`.  `pre-fix.log.gz` retains the
failing regression; `idle_nomwait_is_value_two_not_poll` now covers both values
with literal inputs.

## Verification

- Focused host tests: 3 `kernel-idle`, 5 `processor_cst`, and 3 `processor_pdc`
  tests pass.  The idle tests cover exact parsing, repeated poll state,
  malformed-input preservation, overflow rejection, and the ACPI disable
  predicate.
- Workspace job `14f5f39d5580`: exit 0, **2,206 passed, 0 failed, 0 ignored**;
  all 11 staged Rust/tool/test input IDs match the raw log and current index.
- Release `kernel-idle` + `acpi-parse` + `acpi-acpica`: **273 passed, 0 failed,
  0 ignored** (`release-acpi-tests.log.gz`).  Host and target Clippy exit 0;
  `fmt-idle.log` and `fmt-changed.log` record the formatting checks.
- Six matched reference/candidate early-diagnostic scenarios pass: `nomwait`,
  `poll` ordering, reversed ordering, invalid values, bare `idle`, and repeated
  empty/poll/nomwait options.  `differential.txt` compares the exact message
  sequences and checks completion, absence of model panics, and image identity.
  Raw logs, metadata, receipts, and the comparison script are preserved in
  `differential-logs.tar.gz` and `differential-receipts.tar.gz`.
- Payload build/verify passed on image
  `5dc8322dec602633292b8709c4fa9539c5d957ecfccb18dda44d1399b901a9d8`;
  `build-record.json`, `image.sha256`, and `verify.log.gz` are preserved.
- Payload matrix job `4706c947725f`: exit 0, **20/20 DIFF-PASS**, with eight
  final boots reaching orderly shutdown and no model panic.  `reg512` used the
  permitted PIT retry on attempt 2; the failed attempt and all raw logs are in
  `matrix-logs.tar.gz`.  `matrix-validation.txt` checks every verdict,
  completion marker, image identity, and all 11 input IDs.

## Remaining gates

Actual `select_idle_routine`, `mwait_idle`/`default_idle`, and scheduler use of
`cpu_idle_force_poll` are not claimed.  Full `boot_cpu_data` feature filtering/
forced capabilities, Xen dom0 sanitization, the early `_PDC` namespace walk,
the missing-selected-MADT UP/MPS fallback, and production outgoing-CPU RCU
remain open; `smp` stays `recheck`.
