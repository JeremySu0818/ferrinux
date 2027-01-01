# Final published `__per_cpu_offset` Q35 matrix — 2027-01-01

Job `34da41c37e0a` exited `0`: **20/20 comparisons passed**, with zero failed
checks. Every one of the eight boots reached the model on attempt 1; there were
no retries. This includes the `reg512` boot that timed out in the preceding
attempt.

Tested image:
`98b6ab5f50ce6c0303f8b69fc9aff42655101b5d20edc6988571a3890e611736`.
The exact staged and current Rust/tools/tests input SHA256 was
`25f45eb65ec6f2fb6817e751e44f220f1b143f8a41aef7951312c63db601515b`.
All eight raw logs contain the init completion marker and expected image/QEMU
metadata, with no model panic. Every flag boot also contains `Memory:` and
`Run /init as init process`.

All 20 comparison reports are `DIFF-PASS`. Raw attempts, runner receipts, logs,
metadata, and comparison reports are preserved in this directory. The preceding
failed attempt remains in `../failed-final-matrix/`; focused 512 MiB controls
remain in `../512-probe/` and `../flag512-probe/`.

This closes only the candidate's 20-check Q35 matrix. Full per-CPU contents,
`this_cpu_off` and new-chunk/population paths, exact NPROC geometry, registry
storage, live SMP/RCU behavior, exact warning rendering, `__ro_after_init`
protection, and hotplug reinsertion remain open.
