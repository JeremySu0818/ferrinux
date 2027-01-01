# Matrix retry diagnostic

Job `1642a61f6a3e` exited `1` with 18/20 comparisons passing on the same
immutable formatted image. All eight boots completed on attempt 1. The only
failures were `flag512` meminfo and RCU-window checks: its serial capture ended
after 125 lines with the init markers but lacked the Memory line and SLUB window
delimiters. The other 18 comparisons, including both 2048 MiB boots and both
4096 MiB boots, are `DIFF-PASS` and replay byte-identically.

`matrix-retry-failed/` preserves the complete raw evidence and
`matrix-retry-failed-audit.log` records the independent audit. Focused current
and previous-image `flag512` boots (`c3df3d4d49b7` and `f7b1209000cd`) each
produced 392 lines and passed meminfo, zonemap, RCU-window, and cmdline/logbuf
`DIFF-PASS` checks. This supports transient serial truncation, but does not
replace a fresh full matrix. Full retry `7539d6ab8b10` is running on the same
immutable image. The separate focused regular 512 MiB boot (`8e23d2eb839d`)
also completed and passed `compare_boot` with `DIFF-PASS`; it does not close the
full matrix gate. The stalled retry boot is the regular 512 MiB path; focused
regular reproduction `8e23d2eb839d` is also being run because the meminfo pass
does not cover that path.
