# Eight-token counterexample (first attempt)

The equal 857-byte command lines contain either eight comma-separated
100-byte blacklist tokens or a dotted unused-option control. Raw logs,
metadata, exact append files, runner receipts, and job receipts are retained
here.

Reference jobs `ef431d8a97de` (blacklist) and `c47c78f69811` (control)
completed with `NPROC:done`. The blacklist case reported `CUR=MAX=7880`;
the control reported `CUR=MAX=7881`. This is the predicted one-page effect of
the real per-entry/string allocations with command-line buffer length held
constant.

Current Rust job `05790bfa5892` completed the blacklist case with
`CUR=MAX=8029`, matching its prior no-allocation geometry rather than showing
the reference's producer transition. The first Rust control job
`89180445b527` hit the documented PIT `pit-fail` flake and timed out; it is
preserved as a failed attempt, not a differential result. Fresh control job
`6addb8e35a0a` completed with `CUR=MAX=8029`, so the completed comparison is
reference `7880` versus `7881`, Rust `8029` versus `8029` for blacklist versus
control. The retry receipt and raw log are retained alongside the failed PIT
attempt.

The existing cross-image NPROC DIFF-FAIL remains open. This experiment does
not synthesize a reservation or replace a real producer with a hard-coded
value.
