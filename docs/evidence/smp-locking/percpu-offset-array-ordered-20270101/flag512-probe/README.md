# Focused 512 MiB flag controls — 2027-01-01

Fresh Rust and pinned-reference boots used QEMU 11.1.4, q35, `qemu64`, 512 MiB,
four CPUs, the shared initramfs, and `console=ttyS0 panic=-1 ferrinux.meminfo`.
Both completed with the init completion marker.

For the Rust capture:

- `check_meminfo.py` against `tests/golden/reference-m512-boot.log`:
  **DIFF-PASS**.
- `check_rcu_window.py` against the same golden: **DIFF-PASS**.
- `compare_boot.py` between the matching fresh reference and Rust captures:
  **DIFF-PASS**.

Raw logs, metadata, and reports are preserved here. These focused controls do
not replace the full matrix or its original attempt ledger.
