# Focused 256 MiB reproduction

Job `ec6595242fd6` passed with exit 0 on the unchanged final image
`c2cf1deb5f3e89ab51db64a840c71b6707a8b1490fe3f1f0947c6e98d0bd1dcd`.
The reproduction has 391 lines, including the `Memory:` record, and reaches
`isa-debug-exit` with the normal completion marker.

Both checks that failed in the full matrix now pass:

- `check_meminfo.txt`: `DIFF-PASS`, including total `261620K` and the live
  counter invariants.
- `check_rcu_window.txt`: `DIFF-PASS`, including the SLUB/Memory delimiters and
  the complete window.

The earlier full-matrix `flag-256` capture was therefore a non-reproducible
truncated serial stream, not a demonstrated kernel regression. The failed
attempt remains preserved in `../matrix-final-failed-20270101/`; this focused
result does not replace the required fresh full matrix.
