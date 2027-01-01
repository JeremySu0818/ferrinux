# Focused 512 MiB flag controls — 2027-01-01

The second full-matrix job `2b2dad8e4a45` failed at `flag512` with a pre-kernel
timeout. Fresh Rust and pinned-reference boots used QEMU 11.1.4, q35,
`qemu64`, 512 MiB, four CPUs, the shared initramfs, and
`console=ttyS0 panic=-1 ferrinux.meminfo`. Both completed with the init
completion marker:

- Rust: `rust-flag512-20270101T044143Z.log`
- Reference: `reference-flag512-20270101T044146Z.log`

For the Rust capture, `check-meminfo.txt`, `check-zonemap.txt`,
`check-rcu-window.txt`, and `check-cmdline-logbuf.txt` each report
`DIFF-PASS` against `tests/golden/reference-m512-boot.log`.
`compare-reference-rust.txt` also reports `DIFF-PASS` between the matching
fresh reference and Rust captures.

These focused controls investigate the timeout; they do not replace or erase
either full-matrix failure. A full 20-check matrix pass is still required.
