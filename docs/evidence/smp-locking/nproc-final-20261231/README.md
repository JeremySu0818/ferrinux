# NPROC memblock and brk milestone

> Superseded by the `fork_init`-boundary ordering correction in
> `docs/evidence/smp-locking/nproc-order-final-20261231/`; retained for history.

Final image `b1b615caac2831802dd0522acae74d22b3efff5a30dc79188a74fb5fa4059c9a`.

- `xtask verify` and the image round-trip pass; see `build-record.json`.
- Workspace job `10f9bb2ce277`: **2,478 passed**, zero failed and zero ignored,
  across 408 result groups. The original compressed log and job record are
  retained here.
- Q35 matrix job `b4980727070e`: **20/20 DIFF-PASS**, with all eight boots on
  attempt 1 and no retries. Raw logs, metadata, and comparisons are under
  `matrix/`.
- The exact-image NPROC probe is a **DIFF-FAIL**, not a parity claim:
  reference `CUR=MAX=7881`, Rust `CUR=MAX=8030`; `RC=0`, `BADRC=-22`, and
  `NULLRC=-14` match. See `differential.json`, `reference.log`, `rust.log`, and
  `probe.rs`.

The implementation preserves memblock reservation flags, models the dedicated
early-brk arena and used-extent reservation, snapshots the memblock estimate
before `acpi_subsystem_init`, and exposes a bounded NPROC `getrlimit` path.
The remaining mismatch tracks the replacement image's different reservation
geometry. No synthetic reservation or hard-coded reference NPROC value is used;
the cross-image parity conflict and general runtime NPROC/sysctl work remain
open. See `docs/inventory/obligations/setreuid-prerequisites.md`.
