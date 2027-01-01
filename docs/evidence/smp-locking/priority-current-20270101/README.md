# Current priority/debug differential — 2027-01-01

The existing `SO_PRIORITY`/`SO_DEBUG` implementation at HEAD was verified with
the unchanged `probe.rs` and `probe-initramfs.cpio.gz` from
`../priority-debug-20261231/`.

## Conditions and identities

- Pinned reference kernel:
  `/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage`
  (`eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`).
- Rust image:
  `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`.
- QEMU 11.1.4, q35, `qemu64`, 2048 MiB, four CPUs,
  `console=ttyS0 panic=-1 nokaslr`, marker `SO-PRIORITY-DEBUG:done`.
- Probe source SHA256 `810994193a284979ca1a5b13754b5c73f0e77152dfbdefe9425d847c6800aeea`;
  initramfs SHA256 `f778318fab76b5e2c45343e3f8de35b22d30ea16179b26987f148d3fc9819f43`.

The reference reached the marker with QEMU exit `0`; Rust reached it through
`isa-debug-exit` with exit `99`. The comparison covers the complete probe
transcript, not the different shutdown mechanisms.

## Result

`comparison.txt` reports **DIFF-PASS; complete transcript 1008 bytes per side**.
It covers initial UID/GID/EUID/EGID, default priority/debug state, signed priority
range and capability fallback, u32 round trips, debug enable/clear behavior,
short and negative lengths, bad pointers, and prefix-copy behavior.

Raw logs and metadata, the probe, initramfs, comparator, and comparison report
are preserved here. This verifies the bounded initial-credential priority/debug
path on this image. It does not establish unprivileged live transitions,
user-namespace creation/mapping, exec credential changes, LSM/audit effects, or
general socket/SMP parity.
