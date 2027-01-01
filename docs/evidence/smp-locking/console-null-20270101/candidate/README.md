# Null/empty console candidate — 2027-01-01

Job `a96a4f76f5c1` exited `0` on HEAD `266ce705…`.  The build log, xtask
record, verified image metadata, and exact staged patch are preserved here.

- Image: `e7fe4c4ca052b19590fe3768fa2c0100b6913a8ab4ecdc1fc578b1ba34fa28c8`.
- Staged patch SHA256: `b96ff033986aa603d2021e2f94d1bfacd80928947e3055f29074d130d946d4a7`.
- `xtask verify` passed; see `verify.log`.

Both `console=null panic=-1` and `console= panic=-1` now produce QEMU exit `99`
without the init completion marker, matching the reference’s no-console
behavior.  The normal `console=00:03:0.0 panic=-1` control still reaches
orderly shutdown with the association, report, and enable records.

The raw early BIOS/VGA screen-clear tail remains different from the reference,
as it was in earlier default candidate captures; this is a separate boundary,
not a claim of whole-image parity.  Final workspace and Q35 gates are pending.
