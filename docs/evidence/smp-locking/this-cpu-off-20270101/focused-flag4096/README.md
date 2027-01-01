# Focused 4096 MiB flag probe — 2027-01-01

This probe follows failed Q35 job `ea442ebdf961`; it does not erase or
replace that failed matrix. The original capture is preserved in
`../failed-matrix/`.

## Conditions and inputs

Both fresh boots used QEMU 11.1.4, q35, `qemu64`, 4096 MiB, four CPUs, the
same initramfs, and:

```text
console=ttyS0 panic=-1 ferrinux.meminfo
```

The Rust image was `dfc1037fcd8907880b93e9301686921746f9b5603700e512eb335dcdba789b02`.
The pinned reference image was
`/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage`
with SHA256 `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.
The Rust/tools/tests input SHA256 remained
`3c3d0c3b51c81c462435e57a5454e1dee580ea9413e54bfa60b3b3b667e3e0d4`.

## Results

- The fresh Rust capture has 398 lines, including `Memory:`,
  `smp: Brought up 1 node, 4 CPUs`, and `Run /init as init process`, followed
  by the initramfs completion markers. It has no panic marker.
- `check_meminfo.py` against `tests/golden/reference-m4096-boot.log`:
  **DIFF-PASS**.
- `check_rcu_window.py` against the same golden:
  **DIFF-PASS**.
- `compare_boot.py` between the fresh pinned-reference and fresh Rust
  captures, with both metadata files and identical append strings:
  **DIFF-PASS**.

The raw reference/Rust logs, metadata, and full checker reports are preserved
here. The earlier matrix capture ended its kernel protocol stream after
`..TIMER` despite containing initramfs completion markers; this focused fresh
capture does not reproduce that truncation. The full matrix rerun remains the
authoritative candidate gate until its raw results are inspected.
