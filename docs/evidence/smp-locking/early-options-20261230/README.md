# Early-option integration — 2026-12-30

## Scope and source identity

Base HEAD is `2026ac69514e87d7928b82cfec6d8aec5bd52f8d`; the pinned Linux
reference is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The candidate adds `NextArg::find_param` for first-match and bare-`--`
semantics, uses it in the shared early-parameter helper, and moves `iommu` and
`swiotlb` handling into the established ordered early pass.  The later
`detection`/allocation era no longer parses those options a second time.
Quoted values, hyphen/underscore names, and delimiter handling now cover the
`iommu`, `swiotlb`, `netconsole`, `idle`, and `acpi_apic_instance` callers.

## Counterexample and limits

The quoted `iommu="forcesac"` control initially exposed a late warning and the
B-39-1 out-of-model gate.  Moving the handler early makes the warning match
pinned ordering, but the gate remains intentionally out of model; it is not a
passing iommu-option result.  The acceptance differentials use the implemented
`swiotlb` and `netconsole` paths instead.

## Verification

- Independent C oracle: 18 targeted forms and 346 exhaustive short forms match
  the Rust tokenizer, including empty quotes and bare `--`.
- Five focused `cmdline` host tests pass, including `find_param` quote, name,
  first-match, and delimiter cases.
- Workspace job `01bf1b942b12`: exit 0, **2,211 passed, 0 failed, 0 ignored**;
  all three staged Rust input IDs match the raw log and index.
- Release `cmdline` + `kernel-idle` + `acpi-parse` + `acpi-acpica`: **278
  passed, 0 failed, 0 ignored** (`release-tests.log.gz`).  Host and target
  Clippy exit 0.
- Three new early-option differentials pass: quoted `swiotlb="force"`, quoted
  `swiotlb` with a bare `--`, and hyphenated `net-console=""`.  Eight prior
  tokenizer/idle controls also pass on the same image, for **11 final
  early-option controls**.  `differential.txt.gz` and `final-controls-differential.txt.gz`
  retain the exact observations and image checks.
- Payload build/verify passed on image
  `dab1dd5b5373b7252c6125475448004a1ba7084439f5992e095d13677bbb7d49`;
  `build-record.json`, `image.sha256`, and `verify.log.gz` are preserved.
- Payload matrix job `dc1542a63b89`: exit 0, **20/20 DIFF-PASS**, with all
  eight boots complete on attempt 1 and no model panic.  `matrix-validation.txt`
  checks every verdict, completion marker, image identity, and all three input
  IDs; `matrix-logs.tar.gz` preserves the raw matrix.

## Remaining gates

The B-39-1 iommu-option gate, actual idle-routine selection and scheduler poll
execution, additional early-option consumers, full `boot_cpu_data` feature
filtering/forced capabilities, Xen dom0 sanitization, the early `_PDC` namespace
walk, the missing-selected-MADT UP/MPS fallback, and production outgoing-CPU
RCU remain open; `smp` stays `recheck`.
