# Focused 512 MiB controls — 2027-01-01

Fresh Rust and pinned-reference boots used QEMU 11.1.4, q35, `qemu64`, 512 MiB,
four CPUs, the shared initramfs, and `console=ttyS0 panic=-1`.

- Rust image `98b6ab5f50ce6c0303f8b69fc9aff42655101b5d20edc6988571a3890e611736`
  completed with 391 lines and the init completion marker.
- The pinned reference completed with 396 lines and the same marker.
- `compare_boot.py` between these matching captures: **DIFF-PASS**.

These are separate focused reproductions, not replacements for the full matrix.
The original matrix's `reg512` attempt was still at the pre-kernel `Booting from
ROM..` capture when inspected; its raw attempt remains part of the matrix gate.
