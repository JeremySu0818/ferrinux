# NPROC fork_init ordering milestone

Final image `c030432952178951f3050c445d14c382294ad9db6e91f2195e57026c6b089763`.
This candidate moves the memblock snapshot to the pinned `fork_init` boundary
between `pid_idr_init` and the later proc/security/VFS initializers.

- `xtask verify` and the image round-trip pass; see `build-record.json`.
- Workspace job `5d90d795388a`: **2,478 passed**, zero failed and zero ignored,
  across 408 result groups. The original compressed log and job record are
  retained here.
- Q35 matrix job `0348e1744672`: **20/20 DIFF-PASS**, with all eight boots on
  attempt 1 and no retries. Raw logs, metadata, and comparisons are under
  `matrix/`.
- The exact-image NPROC probe is a **DIFF-FAIL**, not a parity claim:
  reference `CUR=MAX=7881`, Rust `CUR=MAX=8030`; `RC=0`, `BADRC=-22`, and
  `NULLRC=-14` match. See `differential.json`, `reference.log`, `rust.log`, and
  `probe.rs`.

The implementation preserves memblock reservation flags, models the dedicated
early-brk arena and used-extent reservation, snapshots the memblock estimate at
the pinned producer boundary, and exposes a bounded NPROC `getrlimit` path.
The remaining mismatch is consistent with the replacement image's different
reservation geometry. No synthetic reservation or hard-coded reference NPROC
value is used; cross-image parity and general runtime NPROC/sysctl work remain
open. See `docs/inventory/obligations/setreuid-prerequisites.md`.

## Reservation geometry follow-up

Controlled snapshot jobs `b0a5255f1954` (reference) and `8d93c4c7e9f8` (Rust)
were intentional GDB kills and are not passing suites. At the pinned estimate
boundary, the reference reported `nr_pages=0x7b240` (504,384), while Rust
reported `nr_pages=0x7d79b` (513,947); these produce the recorded `7881` and
`8030` values. Both had `MEM_TOTAL=0x7ff7dc00`.

The reference had 39 reserved regions and a `0x2952000`-byte kernel-image
reservation at `0x1000000`. Rust had 13 regions, with `0x49de10` at that base
and a separate `0x11000` extent at `0x149e000`. The reference also had
additional ACPI/metadata reservations absent from the Rust list. The dumps are
in `geometry-reference/` and `geometry-rust/` with their GDB scripts and raw
logs. This confirms different cross-image reservation geometry; it does not
justify synthesizing a reservation or hard-coding `7881`. The exact DIFF-FAIL
and the remaining geometry conflict stay open.
