# Matrix retry assessment

Matrix job `79f8ba1ae5a4` failed 16/20 because `flag4096` timed out after 180
seconds with only SeaBIOS output. Its four failed comparisons are retained in
`matrix-retry-failed/`; the other 16 comparisons were `DIFF-PASS`. GDB probes
were running concurrently during that attempt, so it is not a clean full-matrix
result.

The isolated candidate reproduction `1fd88d604d5c` then completed with a
397-line log containing `Memory:`, calibration, and the init completion marker.
All four 4096 MiB comparisons passed: `check_meminfo`, `check_zonemap`,
`check_rcu_window`, and `check_cmdline_logbuf`.

The matched live HPET differential in `gdb-final/differential.json` confirms the
same physical record address, 0x49 reservation, range/flags/name, parent/root
relationship, and re-homed `PNP0103:00` child on reference and candidate. Whole
reservation geometry and NPROC remain open. A clean full matrix with no
concurrent VMs is still required before commit.
