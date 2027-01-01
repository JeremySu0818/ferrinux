# Per-CPU CPU-number Q35 matrix — 2027-01-01

Job `83dbf4815c73` exited `0`: **20/20 checks passed, zero failed**. Every boot
reached its model on attempt 1; there were no retries. All 20 comparison reports
are `DIFF-PASS`.

Tested image: `7807aea07b62397c4eb968ff5efeb22dcf29c69f709a9bc75d6912f2c4313be5`.
The exact staged Rust/tools/tests patch SHA256 at the matrix was
`40a4fbdffaa708ef46a36a6248044ed93b613d1b0d2f69e927d91450da1011bc`.
All eight raw logs contain the init completion marker and expected image/QEMU
metadata, with no model panic.

Raw attempts, runner receipts, logs, metadata, and comparison reports are
preserved in this directory. This closes only the candidate's 20-check Q35
matrix. Full per-CPU contents, earlier scheduler transitions, new-chunk and
population paths, exact NPROC geometry, registry storage, live SMP/RCU behavior,
exact warning rendering, and hotplug reinsertion remain open.
