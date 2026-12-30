# `next_arg` tokenizer repair — 2026-12-30

## Scope and source identity

Base HEAD is `e285e6f5d9477b9e58be3fa2812b483e105dfb7d`; the pinned Linux
reference is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The candidate adds `lib/cmdline` with the pinned `next_arg` quote/whitespace
rules and `parameq` hyphen/underscore normalization.  The combined early
`idle=`/`acpi_apic_instance` pass now uses that tokenizer, preserving bare
versus empty values and command-line order.

## Counterexample and oracle

Before the fix, `idle="poll" acpi-apic-instance=2` produced only
`Malformed early option 'idle'` in Rust; pinned Linux emitted
`process: using polling idle threads` and `ACPI: Shall use APIC/MADT table 2`.
The pre-fix logs and receipts are preserved as `rust-quoted-prefix.log.gz` and
`reference-quoted.log.gz`.

An independent C oracle (`oracle.c`) and Rust probe (`rust_probe.rs`) agree on
18 plain, quoted, empty, whitespace, and malformed forms in
`oracle-comparison.txt.gz`.  Four focused host tests cover the same boundaries.
A second exhaustive probe matches 346 short forms, including empty quotes and
bare `--`, in `exhaustive-comparison.txt.gz`.

## Verification

- Workspace job `cbfb076cf69a`: exit 0, **2,210 passed, 0 failed, 0 ignored**;
  all seven staged Rust/tool/test input IDs match the raw log and index.
- Release `cmdline` + `kernel-idle` + `acpi-parse` + `acpi-acpica`: **277
  passed, 0 failed, 0 ignored** (`release-tests.log.gz`).  Host and target Clippy
  exit 0.
- Eight matched reference/candidate early-diagnostic scenarios pass: the
  quoted/hyphenated counterexample, bare `--` delimiter, `nomwait`, poll
  ordering, reversed ordering, invalid values, bare `idle`, and repeated options.
  `differential.txt.gz` checks exact message sequences, completion, model-panic
  absence, and image identity; raw logs and receipts are archived.
- Payload build/verify passed on image
  `99f25c63f6591451ef93d0db77d8c65d78c1cd0726f288c0ecbac7ccd880fc51`;
  `build-record.json`, `image.sha256`, and `verify.log.gz` are preserved.
- Payload matrix job `39ca5fa002c1`: exit 0, **20/20 DIFF-PASS**, with all
  eight boots complete on attempt 1 and no model panic.  `matrix-validation.txt`
  checks every verdict, completion marker, image identity, and all seven input
  IDs; `matrix-logs.tar.gz` preserves the raw matrix.

## Remaining gates

Other early-option consumers and the complete idle execution/scheduler path
remain open.  Full `boot_cpu_data` feature filtering/forced capabilities, Xen
dom0 sanitization, the early `_PDC` namespace walk, the missing-selected-MADT
UP/MPS fallback, and production outgoing-CPU RCU remain open; `smp` stays
`recheck`.
