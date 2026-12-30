# No-MADT/no-MPS fallback probe — 2026-12-30

Status: partial unit implemented and differentially verified; local commit is
pending.  `smp` remains active/`recheck`, and no full SMP or byte-exact full-log
parity claim is made.

## Decisive input and ownership

The pinned `mpparse_find_mptable`/`smp_scan_config` path returns without setting
`smp_found_config` or `mpf_found` when no valid floating pointer is present.
The Rust `f16e_find_mptable` caller instead raised `FERRINUX-PANIC-MODEL: f16
mp-absent`.  The early MPS scan owns that state; later ACPI, APIC-mode, and
topology callers own the fallback.

The fixture uses the existing two-MADT initramfs and
`acpi_apic_instance=3`, so the selected MADT is absent.  A GDB probe at the
first `smp_scan_config` entry verifies the original `_MP_` signature and
checksum at physical `0xf66c0`, writes sixteen zero bytes, and reads them back
before continuing.  Thus both kernels receive the same no-valid-MPS input.  The
initramfs is preserved as `missing-instance.cpio` (SHA-256
`b88381fb46b98bef77bdf657cb0def9b79c6cd6cc49bc9ae6aff0b0a69580c0e`).
The probe scripts and injection receipts are preserved beside this file.

Removing only an initrd APIC override was rejected as an oracle: the firmware
MADT remained and the reference still used four CPUs.  The duplicate-MADT /
missing-instance fixture is the reachable no-selected-MADT control.

## Reference result

`before/reference/reference.log` and its metadata record QEMU 11.1.4, q35,
qemu64, 2048 MiB, four CPUs, and the verified injection.  The reference reaches
`FERRINUX-INIT: done, requesting orderly shutdown` with:

- `CPU topo: Allowing 1 present CPUs plus 0 hotplug CPUs`
- `APIC: ACPI MADT or MP tables are not detected`
- `APIC: Switch to virtual wire mode setup with no configuration`

There is no `found SMP MP-table` line and no `No APIC-table, disabling MPS`
warning because no MPS configuration was found to disable.

## Pre-fix Rust result

`before/rust/rust.log` uses image SHA-256
`0859c9208a77e853ca8d54fd631fda424cbe573bde464a1217ba49afbc218f81` and ELF
SHA-256 `013504bc4fcfae4974866ce7355059d2a6de66fff0bf9dd00798fb3a583d8926`.
With the identical verified injection it stops after 29 lines at
`FERRINUX-PANIC-MODEL: f16 mp-absent out of model 0x9fc00`; it does not reach
orderly shutdown.  The raw logs, metadata, GDB output, injection receipts, and
QEMU stderr are retained under `before/`.

## Candidate and neighboring control

The minimal empty-scan correction was built by job `fe3f9a3596b8` as image
`68a6722b82263584ba875fef08ccc5c4ce92b37c292bc008b128899258aacbe8`; `xtask
verify` passed.  Workspace job `cfaf8137e66a` passed 2,246 tests with zero
failures or ignores, and normal matrix job `e72d17d3a77a` passed 20/20 with eight
first-try boots.  Receipts and raw output are under `build-work/`,
`workspace-candidate.log.gz`, and `matrix-final/`.

The identical no-MPS/no-selected-MADT probe now reaches orderly shutdown.  The
19 timestamp-independent MPS/ACPI/APIC/topology observations match the reference
in `compare.txt`; the complete normalized differences remain in
`full-normalized.diff` and are not hidden.  The candidate raw files are under
`after/rust/`.

A neighboring no-MPS/valid-MADT control uses `control-valid-madt/valid-madt.cpio`
(SHA-256 `cef79b4d4471f33094ecaee5957821585c7feb27356dd9d91595923e79f335e2`).
Both kernels retain ACPI SMP with `3 present CPUs plus 1 hotplug CPUs` and
symmetric I/O, rather than incorrectly forcing UP.  Its 17 selected observations
match in `control-valid-madt/compare.txt`; both logs shut down without a model
panic.

Full warning stack/register dumps, the type-2 raw NULL-dereference mismatch,
physical page boundaries and non-Q35 mappings, hot-add/RCU/uevent, MSI/proc,
and the other SMP gates remain open.  This unit does not claim fallback or SMP
completion.
