# Current receive-priority option differential — 2027-01-01

The existing `SO_RCVPRIORITY` option-state and generic ABI path at HEAD was
verified with the unchanged `probe.rs` and `probe-initramfs.cpio.gz` from
`../netlink-rcvpriority-20261231/`.

## Conditions and identities

- Pinned reference kernel:
  `/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage`
  (`eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`).
- Rust image:
  `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`.
- QEMU 11.1.4, q35, `qemu64`, 2048 MiB, four CPUs,
  `console=ttyS0 panic=-1 nokaslr`, marker `SO-RCVPRIORITY:done`.
- Probe source SHA256 `3ac53480be03e308e74029625a54aa3fcc70e7ba33553eba54d2cb064b6aeee8`;
  initramfs SHA256 `2787b2d9da9013e781af9a23d1c6f18c5fe40790ef3bde54685ea939d2451e97`.

The reference reached the marker with QEMU exit `0`; Rust reached it through
`isa-debug-exit` with exit `99`. The comparison covers the complete probe
transcript, not the different shutdown mechanisms.

## Result

`comparison.txt` reports **DIFF-PASS; complete transcript 548 bytes per side**.
It covers the default state, nonzero normalization, clearing, short set/get,
bad pointers, negative lengths, and prefix-copy behavior.

Raw logs and metadata, the probe, initramfs, comparator, and comparison report
are preserved here. This verifies the bounded option-state and ABI path on this
image. It does not claim ancillary delivery for other protocol families or
close the general socket, credential, listener, RCU, or SMP gates.
