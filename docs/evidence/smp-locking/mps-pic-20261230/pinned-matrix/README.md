# Pinned-QEMU PIC/UP matrix — 2026-12-30

Job `6233e905e08c` completed with exit 0.  The command was
`bash tools/tests/run_matrix.sh mps-prt-shared-pinned-20261230`, using
`/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64`
(`QEMU emulator version 11.1.4`).

## Tested inputs

- HEAD: `6817a6ecae877f6586c4c21edc761e98072ec265` (the job used the live
  staged candidate; no Rust or tool input was edited during the run).
- Image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256
  `26ba60da11e2f6928b911a498147a9a57fe9e757a036a055dea081dc9e4cb491`.
- Initramfs: `/home/jeremy/ferrinux-ref/initramfs-test.cpio.gz`.
- Machine/CPU: q35/qemu64, four virtual CPUs per boot.
- The staged Rust/tools/tools-test diff hash and the empty unstaged-input
  check are recorded in `matrix-inputs.txt`.

## Raw result

All eight boots (`reg` and `flag` at 256, 512, 2048 and 4096 MiB) reached
`FERRINUX-INIT: done, requesting orderly shutdown` on attempt 1.  Every
metadata file records QEMU 11.1.4, the image hash above, and `qemu_exit=99`.
The raw logs contain no `FERRINUX-PANIC-MODEL` sentinel.  The driver log and
`attempts.txt` report `MATRIX ... pass=20 fail=0 (of 20)`.

The 20 comparison files under this directory are all `DIFF-PASS`: four
regular-boot comparisons and sixteen flag-boot window comparisons.  The raw
logs, attempt receipts, metadata and comparisons are preserved here rather
than only in the job registry.

This establishes the normal four-CPU payload matrix for this exact image.  It
does not establish the missing-selected-MADT/UP fallback, full MSI delivery,
proc/sysfs behavior, production RCU lifetime, or the ACPI link-flag and
`_PRT` counterexamples under review.  Those remain open; see
`../invalid-qemu-matrix/README.md` for the separate invalid QEMU 11.2 run and
`/tmp/opencode/mps-review-findings.md` for the review notes.
