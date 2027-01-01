# Rejected full-matrix capture

Job `0e7ca65e4ff2` exited `0` and printed 20/20 `DIFF-PASS` verdicts, but the
raw `reg-512` capture is incomplete: it has 125 lines (124 displayed lines in
some readers) versus 391 lines in the prior complete control and 396 lines in
the golden. It stops after `..TIMER` and then contains only the init markers.
The early-line `compare_boot.py` contract still returns `DIFF-PASS`; that verdict
does not prove a complete serial window.

The original QEMU file and preserved copy are byte-identical, so this is not a
copy error. `matrix-truncated/` retains the raw logs, metadata, receipts, and
comparisons. `matrix-truncated-replay.log` records the independent replay and
source/image checks; `matrix-truncated-acceptance.log` marks it rejected.

A focused boot on the same immutable image (`614f0f322db8`,
`reg512-repro/`) produced a complete 391-line log with all late-boot markers and
a `DIFF-PASS` result. That supports a transient capture failure but does not
replace the required full-matrix rerun. The full matrix remains open until a
new run has complete raw logs for every boot.
