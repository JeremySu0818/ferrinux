# Clean matrix attempt assessment

Job `a04976b8e56b` exited 1 with 14/20 comparisons passing. `flag256` timed out
after 180 seconds with only SeaBIOS output, causing its four comparison failures.
`flag4096` reached the init completion marker but its serial capture was truncated
after the APIC timer (129 lines), causing `check_meminfo` and `check_rcu_window`
to fail because `Memory:` is absent. The other 14 comparisons passed.

The isolated `flag4096` reproduction `1fd88d604d5c` had a complete 397-line log
and passed all four comparisons. The first `flag256` focused capture was invalid
and is preserved in `flag256-focused-invalid/`; the second reproduction
`66ba720fb12b` produced a complete 392-line log and passed all four comparisons
in `flag256-repro2/`. No concurrent VM was used for those reproductions. These
captures do not establish a deterministic HPET producer mismatch. The complete
failed matrix, raw logs, metadata, and comparisons are preserved in
`matrix-clean-failed/`.
