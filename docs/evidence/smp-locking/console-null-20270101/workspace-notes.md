# Null-console verification notes

- The first unpaused mixed-B null capture was short and lacked later serial
  records.  Three unpaused repeats and a paused GDB capture contained the complete
  records; see `mixed-candidate/`.  It is retained as a transient anomaly, not as
  proof of a deterministic producer gap.
- The earlier single-family `f11b … 1110` mixed-null failure was fixed by allowing
  `ttynull` in the supported-entry predicate.  Both mixed orders now pass their
  live controls.
- Final debug/release workspace and Q35 matrix results are recorded separately;
  no full-console or SMP closure is claimed.
