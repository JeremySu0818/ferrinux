# Q35 matrix — krealloc ownership candidate

Job `d04bc98e677a` passed with exit 0: **20/20 checks** on image
`6804cef59b035cab935ad7def05d3dc291b6c1d583c3137ac17e4618a56c2c2e`.
The job head is `7f2e2a625c87af045e7ea3784a764cce840122e8` with a live
snapshot; the current HEAD and staged Rust blob identities match the workspace
receipt.

- `reg256` reached the model on attempt 2 after one PIT retry;
- `flag256` reached the model on attempt 2 after one PIT retry;
- `flag2048` reached the model on attempt 2 after one PIT retry;
- every other boot reached the model on attempt 1.

All 20 comparison files report `DIFF-PASS`. All eight final boot logs contain
`FERRINUX-INIT: done, requesting orderly shutdown`, and all eight metadata files
bind the same image hash and completion marker. The three PIT-flake attempt logs
are preserved as `logs/attempts/reg256.try1.log`,
`logs/attempts/flag256.try1.log`, and `logs/attempts/flag2048.try1.log` in the
raw archive.

The complete matrix output, comparisons, attempts, raw QEMU logs, metadata, and
job record are retained here. `matrix-logs.tar.gz` is the raw archive;
`matrix/job.json` is the inspected job record; `../matrix-job.log` is the raw
matrix summary. This is a boot-matrix result, not a live `krealloc` differential
or closure of the allocator, GP, NPROC, loglevel, or SMP gates.
