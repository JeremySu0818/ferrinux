# Q35 matrix retry for the loglevel severity image

Job `00022c66d90c` passed with exit 0: **20/20 checks** on image
`1732264b672e580f9d79b3fc29366aa2baa4ed0653b22112f6fd81270f9d5264`.

- `reg256` reached the model on attempt 2 after one PIT retry;
- `flag2048` reached the model on attempt 3 after two PIT retries;
- every other boot reached the model on attempt 1.

All 20 comparison files report `DIFF-PASS`. All eight final boot logs contain
the init completion sentinel and metadata binds the same image hash. The complete
matrix output, comparisons, attempts, raw QEMU logs, metadata, and job record
are retained here, including the three PIT-flake logs.

The earlier failed matrix attempt and its unchanged-image focused reproduction
are retained separately in `../matrix-failed/` and `../matrix-repro/`; they are
not hidden or counted as the final result. This is a boot-matrix result, not a
claim of full user-#GP or loglevel/debug parity.
