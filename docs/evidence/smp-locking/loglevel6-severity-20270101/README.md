# Loglevel severity work

This directory retains the bounded per-message severity repair and its evidence.
It does not claim full loglevel, boot, or user-#GP parity.

- `build/` records build job `e3461e54c070` and image verification on
  `1732264b…`.
- `workspace/` records workspace job `7c567dc3485b`: **2,624 passed, 0 failed,
  0 ignored**, with exact staged-input identity.
- `probe/` records fresh reference/candidate `loglevel=6`, `loglevel=5`, and
  default-loglevel comparisons. The `loglevel=5` normalized diff is empty;
  `loglevel=6` retains measurement-derived calibration differences and the
  deferred audit record.
- `baseline/` preserves the pre-repair `loglevel=6` logs and the first mismatch.
- `matrix-failed/` preserves failed job `f39ff4aed47c` (16/20 with two truncated
  flag captures); `matrix-repro/` records the unchanged-image focused passes.
- `matrix/` records fresh full-matrix retry job `00022c66d90c`: **20/20 checks**,
  with `reg256` on attempt 2 and `flag2048` on attempt 3 after PIT retries.

The implementation changes only the severity of existing producers. Calibration,
audit, announcement-model subsystems, NPROC reservation geometry, and the other
recorded VFS/SMP gates remain open.
