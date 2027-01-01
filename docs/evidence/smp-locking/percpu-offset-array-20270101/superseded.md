# Superseded array candidate

This directory preserves the first `__per_cpu_offset` candidate and its raw
build, live, workspace, and Q35 evidence. It is **not** the current
implementation or verification claim.

The candidate published the entire offset array before the existing per-CPU
number and topology loops. That changed the state visible if a later per-CPU
initialization failed: Linux publishes each CPU's offset, number, and early
maps in one ordered loop. The candidate was therefore superseded by
`docs/evidence/smp-locking/percpu-offset-array-ordered-20270101/`, which uses
that per-CPU order and has fresh verification.

The earlier passing matrix remains preserved as history; it does not close the
ordering gate or make this candidate current.
