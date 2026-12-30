# Mid-table unknown MPC entry — 2026-12-30

This is an additional differential regression for the existing late-MPC
unknown-entry implementation; no production source change was needed.

## Verified input

At the first parser breakpoint, QEMU physical-memory mode was enabled and the
208-byte MPC table at `0xf66d0` was read and verified.  Entry index 4 at offset
88, originally an interrupt-source entry of type 3, was changed to `0xff`.
Entries after it remain present in the table.  The checksum was recomputed to
`0xc1`, and the complete modified table was read back.  Both sides received the
same bytes; `reference/table-after.bin` and `rust/table-after.bin` have SHA-256
`53eb9aa4759bd7e5c6c9a2872509adf3b7a9942c942e5a246dbfbea1d5b0cdf3`.

The initramfs is
`docs/evidence/smp-locking/late-mpc-20261230/noioapic-all-enabled.cpio`
(SHA-256 `be068436283749f6b45b0df6e9d327ff8ef7df934447a14e7501564471d3cc1c`).
Both runs used QEMU 11.1.4, q35/qemu64, 2048 MiB, four CPUs, and
`console=ttyS0 panic=-1 nokaslr`.  The reference kernel SHA-256 is
`eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`; the Rust
image is `68a6722b82263584ba875fef08ccc5c4ce92b37c292bc008b128899258aacbe8`.

## Matching observations

- `dump-compare.txt`: `DUMP_SEQUENCE_MATCH True`, with 13 rows on each side,
  including the unknown type and the complete table dump.
- `key-compare.txt`: 14/14 selected observations match, including the MPS
  header, `type ff`, the no-explicit-IRQ default fallback, four present CPUs,
  symmetric I/O, four brought-up CPUs, and orderly init completion.
- Both QEMU runs exited 99 without a model panic.  Raw logs, probe receipts,
  table images, and the injection/probe scripts are preserved in this directory.

The complete logs also contain the repository's existing timing and unrelated
output differences; this is not a claim of byte-exact full-log parity or of the
other malformed-MPC, warning-trace, hot-add/RCU/uevent, MSI/proc, physical-map,
or SMP gates.
