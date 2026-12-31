# Runtime NPROC mutation milestone

Candidate image `ef69b96b97663a41718511f0bd9a3d1e6f5016fd8c8421b4d0000c3e103fa005`.

- `xtask verify` and the image round-trip pass; the final build record is
  `build-record.json`.
- Final workspace job `68fa78cc773b`: **2,483 passed**, zero failed and zero
  ignored, across 409 result groups. The original compressed log and job record
  are retained here. Earlier formatting-only candidates are also preserved.
- The final live mutation probe is a **DIFF-PASS for all 31 post-initial
  transition lines**. It covers lowering, invalid pairs, old-value readback,
  unsupported PID/resource, post-commit `EFAULT`, unprivileged denial, lowering,
  and restoration. See `differential.json`, `reference.log`, `rust.log`, their
  metadata, and `probe.rs`.
- Final Q35 matrix job `c8f86ca41c01`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1; no PIT retry was needed. Raw logs, metadata,
  attempts, and comparisons are under `matrix-final/`.
- The initial NPROC values still differ: reference `7881`, Rust `8030`. That
  cross-image reservation-geometry mismatch remains open and is not hidden by
  the mutation comparison.
- Prior-candidate Q35 matrix job `47cfa5bcb804`: **20/20 DIFF-PASS**. `reg256`
  needed the documented PIT retry on attempt 2; every other boot succeeded on
  attempt 1. Raw logs and comparisons are under `matrix-prior/`; superseded
  probe/build records are under `prior-candidate/`.

The implementation stores separate current/maximum NPROC fields, validates
`cur <= max` before publication, requires `CAP_SYS_RESOURCE` only for maximum
increases, supports the current init task, and preserves old-value writeback
ordering. Other resources and other PIDs remain explicit unsupported paths.
