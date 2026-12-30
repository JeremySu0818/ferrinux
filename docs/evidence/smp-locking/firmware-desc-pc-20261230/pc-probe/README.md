# Non-Q35 descriptor and page-boundary probe — 2026-12-30

Status: the pinned `pc` reference and the pre-fix Rust mismatch are preserved.
The corrected candidate build and post-fix comparison are pending.

## Input and reference result

The probe uses QEMU 11.1.4 with `-machine pc`, qemu64, 2048 MiB, four CPUs,
and `console=ttyS0 panic=-1 nokaslr`.  At the first parser breakpoint it
relocates the valid 208-byte MPC table from `0xf66d0` to `0xf6ff0`, crossing
`0xf7000`, updates the MPF pointer/checksum, and verifies all bytes.  The new
extent remains in the 1 MiB BIOS reserve cover.  The initramfs is
`docs/evidence/smp-locking/late-mpc-20261230/noioapic-all-enabled.cpio`.

`reference/reference.log` and `reference/probe.json` record QEMU exit 99 and
orderly init completion.  The reference installs six initial descriptors:
`FACP`, `DSDT`, `FACS`, `APIC`, `HPET`, and `WAET`; there is no `MCFG`
descriptor in this firmware shape.

## Pre-fix Rust result

`before-rust/rust.log` uses image
`68a6722b82263584ba875fef08ccc5c4ce92b37c292bc008b128899258aacbe8` and stops
at `FERRINUX-PANIC-MODEL: f15 tables desc-endstate out of model 0x6` before
the MPC parser.  The GDB wait therefore timed out; it is not a parser result.
The raw log and probe receipts are preserved under `before-rust/`.

## Corrected candidate

The descriptor gate now validates live index targets, signatures, the DSDT
revision, and descriptor flags instead of requiring the Q35 seven-table set.
Host regressions cover both firmware shapes and malformed states.  Corrected
build job `d906a9e7e2a6` produced image
`12db72b52f1c51991747580ae3a60103a6090fb7ec940fa5695d978fb422d940`, and
workspace job `06474b72b636` passed 2,248 tests.  The identical relocation now
reaches the MPC/APIC path: `prefix-compare.txt` matches all 18 selected
observations through symmetric I/O setup.  The next Rust transition is the
separate `device-probe window out of model` failure, while the reference continues
to orderly shutdown.  Full `pc` parity therefore remains open; the initial
annotation build failure is preserved under `../build-failed/`.
