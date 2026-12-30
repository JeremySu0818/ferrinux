# MPC physical page-boundary probe — 2026-12-30

This evidence-only unit tests a declared MPC extent crossing a physical page
boundary; no production source change was needed.

## Verified input

At the first parser breakpoint, the original 208-byte table at `0xf66d0` was
copied to `0xf6ff0`, so the relocated extent crosses `0xf7000`.  The MPF
`physptr` and checksum were updated and read back; the table checksum byte is
`0xbd`, and both table and MPF byte sums are zero.  The new extent remains
within the 1 MiB BIOS
reserve cover (`bios_cover_covers_relocation: true`).  Both sides received the
same table and MPF bytes.  The table images are byte-identical before and after
relocation.

Both runs used QEMU 11.1.4, q35/qemu64, 2048 MiB, four CPUs, and
`console=ttyS0 panic=-1 nokaslr`.  The reference kernel SHA-256 is
`eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`; the Rust
image is `68a6722b82263584ba875fef08ccc5c4ce92b37c292bc008b128899258aacbe8`.
The initramfs is
`docs/evidence/smp-locking/late-mpc-20261230/noioapic-all-enabled.cpio`.

## Results

`compare.txt` records 20/20 matching selected observations: the original MPS
scan, MPC header, all nine topology lines, four present CPUs, symmetric I/O,
four brought-up CPUs, and orderly init completion.  Both QEMU runs exited 99
without a model panic.  Raw logs, probe receipts, table/MPF images, and probe
scripts are preserved in this directory.

An initial probe guard incorrectly compared the relocated end with the original
table's short reservation and rejected the input before any boot result.  That
was a probe bug, not a kernel mismatch; the corrected guard checks the BIOS
reserve cover.  The successful runs above are the only results used here.

Non-Q35 mappings, other physical extents, full warning traces, the type-2 raw
NULL-dereference mismatch, hot-add/RCU/uevent, MSI/proc, and the other SMP gates
remain open.  This is not a claim of complete physical-map or SMP parity.
