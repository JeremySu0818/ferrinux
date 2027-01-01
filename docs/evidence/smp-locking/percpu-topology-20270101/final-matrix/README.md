# Per-CPU topology Q35 matrix — 2027-01-01

Job `ee8d281775d2` exited `0`: **20/20 checks passed, zero failed**. Every boot
reached its model on attempt 1; there were no retries. All 20 comparison reports
are `DIFF-PASS`.

Tested image: `32ab02fe266f212b3fc4ac192ca211a3b035cc51d800c09a3f7037f2ceacc67d`.
The exact staged Rust/tools/tests patch SHA256 at the matrix was
`1427f18211f2666b7148b65dfa95581fcc9cab51aa7efac0840472b428f2b11a`.
All eight raw logs contain `FERRINUX-INIT: done, requesting orderly shutdown`,
metadata identifying that image and QEMU exit `99`, and no model panic marker.

Raw attempts, runner receipts, logs, metadata, and comparison reports are
preserved in this directory. This closes only the candidate's 20-check Q35
matrix. Full per-CPU contents, new-chunk/population paths, exact NPROC and
reservation geometry, registry storage, live SMP/RCU behavior, and successful
hotplug reinsertion remain open.
