# flag512 boot diagnostics

- Matrix job `feae2c19daae` failed 16/20: `flag512` timed out after 180 seconds
  with only SeaBIOS output. The other 16 comparisons were `DIFF-PASS`.
- Focused candidate job `b0616cd55769` returned runner success but produced a
  124-line truncated log without `Memory:` or calibration records. It is
  preserved as an invalid diagnostic, not accepted as a pass.
- Pre-HPET control job `258a538b888c` produced a complete 392-line log and all
  four 512 MiB comparisons passed (`check_meminfo`, `check_zonemap`,
  `check_rcu_window`, and `check_cmdline_logbuf`).
- Second candidate job `c3f24c0321e6` produced a complete 390-line log with
  `Memory:` and calibration records, and all four comparisons passed.

The failed matrix attempt and truncated first candidate attempt are therefore
retained as transient boot/log failures, not evidence of a deterministic HPET
producer mismatch. A fresh full matrix on the unchanged image remains required;
this note does not close that gate.
