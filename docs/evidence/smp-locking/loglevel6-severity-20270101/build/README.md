# Loglevel severity candidate build

Job `e3461e54c070` passed with exit 0. The candidate image is
`1732264b672e580f9d79b3fc29366aa2baa4ed0653b22112f6fd81270f9d5264`.
The raw build log, job record, and build record are retained here.

The build compiled the payload and completed the image round-trip.
`cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin` passed,
including the image round-trip and boot-header checks. The payload retained the
same eight pre-existing warnings as the preceding candidate.

Formatting and the `x86_64-unknown-none` payload check passed. The focused
`printk` early-loglevel tests passed four tests in both debug and release. A
payload `clippy --all-targets` attempt is retained as `clippy.log`; it fails on
the same pre-existing `main.rs:41618` redundant-comparison error, so this is not
a clean payload lint claim. The full workspace result is in `../workspace/`;
the Q35 matrix passed 20/20 with `reg256` on attempt 2 and `flag2048` on attempt
3; see `../matrix/`. The exact `loglevel=6` differential remains **DIFF-FAIL**
for the deferred audit record; calibration
drops require the structural permitted-outcome review; see `../probe/`.
