# Definitive Q35 matrix — 2027-01-01

Job `411b8a472dde` exited `0`: **20/20 checks passed, zero failed**.  Every boot
reached its model on attempt 1; there were no retries.  All 20 comparison
reports are `DIFF-PASS`.

Tested image: `be7f86612d0a5d7828f3554cdc7a1b3b6ead58cdcf1506a15703cb2990b7b75f`.
The exact staged Rust/tools/tests patch SHA256 is
`32940bc0188e315fc154fe3b93e99536925beef9ec8fa84db9a9c267b6baf17c`.
All eight raw logs contain `FERRINUX-INIT: done, requesting orderly shutdown`
and metadata identifying that image and QEMU exit `99`.

Raw attempts, runner receipts, logs, metadata, and comparison reports are
preserved in this directory.  This closes the definitive candidate's 20-check
Q35 matrix only.  Full per-CPU contents, new-chunk/population paths, exact
NPROC/reservation geometry, ttynull, registry-capacity cases, and live SMP
remain open.
