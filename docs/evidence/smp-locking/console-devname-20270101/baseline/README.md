# Baseline devname console reproduction — 2027-01-01

The paired probes use QEMU 11.1.4, Q35, qemu64, 2048 MiB, four CPUs and the
shared initramfs.  The command line is `console=00:03:0.0 panic=-1`.

The pinned reference reaches orderly shutdown and emits, in order,
`printk: associate the preferred console "00:03:0.0" with "ttyS0"`, the
`00:03: ttyS0` report, and `printk: console [ttyS0] enabled`.  The pre-change
Rust image `b69b6c97…` timed out before producing kernel console output.

These are baseline failure records, not a passing differential.  The candidate
implementation is being built and will be compared separately; ttynull,
registry-capacity and general SMP gates remain open.
