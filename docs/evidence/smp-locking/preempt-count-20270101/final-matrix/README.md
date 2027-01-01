# Per-CPU preemption Q35 matrix — 2027-01-01

Job `8d89ecfe2aa7` exited `0`: **20/20 checks passed, zero failed**. Every boot
reached its model on attempt 1; there were no retries. All 20 comparison reports
are `DIFF-PASS`.

Tested image: `375470b06e007d4a4d3057b41ac4f789d3739e2dc65e962f3ae1ad4adee12fa5`.
The exact staged Rust/tools/tests patch SHA256 at the matrix was
`70061ad5f4864a64e36b27ede5accfd7c170df6cd5ab3738566241429464bcb6`.
All eight raw logs contain the init completion marker and expected image/QEMU
metadata, with no model panic and no preemption warning.

Raw attempts, runner receipts, logs, metadata, and comparison reports are
preserved in this directory. This closes only the candidate's 20-check Q35
matrix. Full per-CPU contents, earlier scheduler transitions, new-chunk and
population paths, exact NPROC geometry, registry storage, live SMP/RCU behavior,
exact warning rendering, and hotplug reinsertion remain open.
