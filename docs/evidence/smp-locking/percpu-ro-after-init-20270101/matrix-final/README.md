# Final Q35 matrix — 2027-01-01

Job `27d57edcfcb3` exited `0` on HEAD `470503026ec6b8973039e82ecd52f2bb21f6c1db`
with image SHA256
`d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`.
The staged Rust/tools/tests object IDs are in `tested-inputs.txt` and were
unchanged during the run.

Result: **20/20 DIFF-PASS, 0 DIFF-FAIL**. All eight boots (`reg256`, `flag256`,
`reg512`, `flag512`, `reg2048`, `flag2048`, `reg4096`, `flag4096`) reached the
model on attempt 1. Every raw log contains the init completion marker, the
expected image hash, no model panic, and QEMU exit `99`. The complete raw output,
reports, attempts, job receipt, and `summary.json` are preserved here.

The two earlier failed full-matrix attempts remain in `../failed-matrix/` and
`../failed-matrix-rerun/`; their pre-kernel timeouts are not erased by this
final green attempt. This closes only the candidate's 20-check Q35 matrix, not
the broader per-CPU, NPROC, SMP/RCU, warning, UART, or hotplug gates.
