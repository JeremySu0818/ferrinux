# Null/mixed Q35 matrix — 2027-01-01

Job `b0570c41d625` exited `0`: **20/20 checks passed, zero failed**.  Every boot
reached its model on attempt 1; there were no retries.  All 20 comparison
reports are `DIFF-PASS`.

Tested image: `858d910661bfed1980aa5b2bd6ea4cc9807b00980c5d99305374893f682b7d58`.
The exact staged Rust/tools/tests patch SHA256 is
`fa325ef38567da8cafd48694ab04bd90555c71017f8013c11006cdf0f3b5d3a6`.
All eight raw logs contain `FERRINUX-INIT: done, requesting orderly shutdown`
and metadata identifying that image and QEMU exit `99`.

Raw attempts, runner receipts, logs, metadata, and comparison reports are
preserved in this directory.  This closes the null/mixed candidate's 20-check
Q35 matrix only.  Full per-CPU contents, new-chunk/population paths, exact
NPROC/reservation geometry, registry-capacity cases, exact MMIO behavior, and
live SMP remain open.
