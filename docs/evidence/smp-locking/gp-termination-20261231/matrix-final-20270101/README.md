# Final Q35 matrix

Job `894cee73b6d0` passed with exit 0: **20/20 checks**, with every boot
reaching the model on attempt 1 and no retries. The image is
`c2cf1deb5f3e89ab51db64a840c71b6707a8b1490fe3f1f0947c6e98d0bd1dcd`.

The complete matrix output, comparisons, attempts, raw logs, metadata, and job
record are retained here. In particular, the 256 MiB `ferrinux.meminfo` boot
has 391 lines, includes the `Memory:` record, and passes both `check_meminfo`
and `check_rcu_window`. The earlier truncated capture and its focused
reproduction remain in `../matrix-final-failed-20270101/` and
`../matrix-final-repro-20270101/`; they are not hidden or normalized away.

This is a boot-matrix result, not a claim of full user-#GP parity. The exact
set-ID differential still records the initial-stack SP and full
register/call-trace differences, plus the open core-dump, CLI/STI, and general
VMA gates.
