# Invalid QEMU 11.2 matrix attempt — 2026-12-30

Job `6b5507f1b41e` was interrupted and is **not a passing or usable matrix
result**.  It ran `bash tools/tests/run_matrix.sh
mps-prt-shared-final-20261230` without setting `FERRINUX_QEMU`, so the runner
selected QEMU 11.2.0 instead of the pinned 11.1.4.

Only the 256 MiB regular and flag boots were attempted.  Both metadata files
record QEMU 11.2.0 and `qemu_exit=124` after 180 seconds.  Their raw logs end
with
`FERRINUX-PANIC-MODEL: portprobe device-drift out of model 0x2` during ATAPI
identification, followed by the timeout termination; neither contains the
init completion marker.  This is the ATAPI identity drift documented in
`tools/qemu/run_kernel.sh` for QEMU 11.2.0, not evidence of a valid candidate
boot.  `cmp-reg-256.txt` also fails the explicit QEMU condition check.  The
individual flag-window checks that passed do not make the incomplete boots a
matrix pass.

The complete copied raw directory is preserved here, including both logs,
metadata, attempt receipts and comparison files.  The job was stopped because
its QEMU input violated the comparison contract, not because of elapsed time.
The replacement job `6233e905e08c` used the pinned QEMU 11.1.4 and is recorded
separately in `../pinned-matrix/`.
