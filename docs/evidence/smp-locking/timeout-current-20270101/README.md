# Current timeout producer differential — 2027-01-01

The existing `SO_RCVTIMEO`/`SO_SNDTIMEO` implementation at HEAD was verified
through the unchanged `probe.rs` and `probe-initramfs.cpio.gz` from
`../timeout-producer-20261231/`. This is a fresh differential, not a replay of
the old investigation's expected failure.

## Conditions and identities

- Pinned reference kernel:
  `/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage`
  (`eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`).
- Rust image:
  `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`.
- QEMU 11.1.4, q35, `qemu64`, 2048 MiB, four CPUs,
  `console=ttyS0 panic=-1 nokaslr`, marker `SO-TIMEOUT:done`.
- Probe source SHA256 `6ab7a0bcef92bd275e8cfe0036ae222d9c922b09a71be4926bd69cd86ebc4993`;
  initramfs SHA256 `26421c0839b3506f596463ffddd69623aba5a6aec872bae47e69d2e0aea949eb`.

The reference reached the marker with QEMU exit `0`; Rust reached it through
`isa-debug-exit` with exit `99`. The comparison covers the complete probe
transcript, not the different shutdown mechanisms.

## Result

`comparison.txt` reports **DIFF-PASS; complete transcript 1114 bytes per side**.
It includes negative old/new receive/send timeout results, the zero transition,
invalid-microsecond errors, positive and clamped conversions, short/zero/overlong
length cases, bad pointers and lengths, and the live warning:

```
sock: sock_set_timeout: `init' (pid 1) tries to set negative timeout
```

Raw logs and metadata, the probe, initramfs, comparator, and comparison report
are preserved here. This verifies the timeout get/set ABI and the real
current-task/rate-limited warning path on this image. It does not close general
socket families, credential/user-namespace producers, listener/RCU behavior, or
the other SMP and foundation gates.
