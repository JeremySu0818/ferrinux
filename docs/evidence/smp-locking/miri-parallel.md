# Parallel Miri validation

## Design

`tools/tests/run_miri.py` builds every requested Cargo Miri test target with
`--no-run`, then executes each target's JSON run-info artifact directly through
`cargo-miri runner` in a target-local process pool. It does not filter tests
within a target. This preserves libtest scheduling and Miri's within-target
race detection while avoiding serial execution of independent targets.

A host `cargo test -- --list` pass supplies the expected test set. The runner
requires every listed test to appear exactly once in the corresponding Miri
log, checks the libtest passed/failed/ignored counts, and fails on any target
error or mismatch. It runs all targets even when one fails and writes raw
per-target logs, `summary.txt`, and `results.json`. There is no timeout in the
runner.

Per-test nextest partitioning is deliberately not used: Miri documents that it
recompiles the test crate for each invocation and that process-per-test mode
can miss races between tests. Whole-target parallelism does not add that
semantic change. It also does not make an individual target parallel: Miri
remains one actual CPU per target, so a large target can still dominate wall
time. Reducing libtest threads or switching to process-per-test execution is
not an acceptance substitute because it can hide those races.

## Measurements (2026-12-26)

The host reported 24 logical CPUs. Available memory was approximately 12 GiB
at measurement time because another large inference process was resident; the
active large Miri process was growing beyond 1.6 GiB RSS. The original runner therefore
used two target-local workers by default, with `--jobs` or
`FERRINUX_MIRI_JOBS` available for a measured override.

The direct-runner benchmark used the same three already-built artifacts for
`defer_tests`, `freelist_atomic_tests`, and `smp_ownership_tests`, with
`MIRIFLAGS=-Zmiri-ignore-leaks` and strict test-set validation:

| Workers | Wall time | Result |
|---|---:|---|
| 1 | 61.329 s | 30 passed, 0 failed, 0 ignored |
| 2 | 59.037 s | 30 passed, 0 failed, 0 ignored |
| 3 | 55.224 s | 30 passed, 0 failed, 0 ignored |

The child usage counter reported approximately 776 MiB maximum RSS for these
small targets; it is not a sum of per-process RSS. The machine-readable
measurements are in `miri-parallel-benchmark.jsonl`. An earlier parser attempt
missed a warning-interrupted libtest line and is retained as
`miri-parallel-parser-failure.log.gz`; the corrected parser has a regression
test and the benchmark above passes all 30 tests.

End-to-end CLI checks with one and two workers both passed all 30 tests
(`RESULT PASS`; `defer_tests` 24, `freelist_atomic_tests` 3,
`smp_ownership_tests` 3). Receipts are preserved as
`miri-parallel-cli-j1-{summary.txt,results.json}` and
`miri-parallel-cli-{summary.txt,results.json}`. The controlled same-artifact
benchmark above, rather than these separately loaded CLI runs, is the timing
comparison.

A direct filtered `lp2_order_boundary_max_allowed_overflow_none` probe passed
but took **662.698 s wall time**, while libtest reported **61.07 s** of test
execution. These clocks alone cannot attribute the gap to compilation.
See `miri-parallel-lp2-probe.json` and `miri-parallel-lp2-probe.log.gz`.

## Full fixtures (2026-12-27)

Miri 1e69bab43c, 24 logical CPUs, about 57 GiB available. The runner
budgets 4 GiB per worker as a heuristic with headroom over the observed
1.6 GiB process. Both runs used four workers automatically. Reproduce
with the command in docs/engineering/verification.md and a fresh directory.

Sampling showed Miri spending time splitting ranges in its race and borrow
trackers. Separate zeroed allocations now back the roots and each sparse
request. Alignment padding keeps the full requested extent inside its
allocation. The original page windows, 65,536 and 4,096 page walks, test
inputs, scheduling and checks remain intact. Existing integer-to-pointer
warnings still limit provenance checking.

On the pending OpenCode source, timing
`MIRIFLAGS=-Zmiri-ignore-leaks cargo +nightly miri test --locked -p slub --test sheaf_tests -- sh3_`
in rust/ took 307.88 s before and 141.53 s after. Both reported 61.10 s
inside libtest. These single samples under varying load measure one case.
There is no matched full-suite baseline.

The commit candidate passed 49/49 in 1671.39 s and 1,843 workspace tests.
The separate run with the pending SLUB changes passed 51/51 in 1848.34 s.
Both ran concurrently. The sheaf target still dominates. See
`miri-full-20261227.tar.gz` for logs and `workspace-miri-full-20261227.log.gz`
for the workspace receipt. No SMP closure is claimed.
