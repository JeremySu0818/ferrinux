# Initramfs trailing-data and concatenation milestone

Final image `316be2bc277474b6c060a546e5a063e59a1109c5d476d2f5d9d4a0e64decd6f0`.
The reference pin is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Bounded operation

The newc parser no longer returns immediately at `TRAILER!!!`. It skips the
trailer entry, resumes the outer archive walk, and recognizes only the exact
unprefixed trailer name. Consequently trailing junk receives the pinned
raw/decompressed diagnostics, and a following archive is parsed into the same
retained file table. The earlier `./TRAILER!!!` regular-file control remains
distinct from the actual trailer.

## Differential evidence

Eight targeted cases match the pinned reference on selected normalized
initramfs diagnostics, `Run /init`, and orderly-shutdown observations:

- raw and gzip trailing `X`, `070707`, and `070700` inputs (six cases);
- raw and gzip concatenated archives whose first archive has no `/init` and
  whose second archive supplies it (two cases).

The concatenated-init probes prove live consumption of the second archive,
not just a host file-table assertion. Two additional controls (the ordinary
valid archive and a distinct-file concatenation) also match. Pre-fix Rust
logs showing the missing trailing diagnostics are retained in
`rust-before-raw/`.

## Verification

- Focused firmware tests: **15 passed** in debug and release.
- Workspace job `dbe6177ad153`: **2,495 passed**, zero failed and zero ignored
  across 409 result groups, with exact staged-input identity.
- Q35 matrix job `6882cacb36b3`: **20/20 DIFF-PASS**, all eight boots on attempt
  1 and no retries. Raw records are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see
  `build-record.json`, `build-command.txt`, and `verify.log`.
- rustfmt passes. Firmware and payload Clippy complete with the existing
  50-warning payload baseline and no new firmware diagnostic.

## Remaining open gates

Duplicate-name replacement semantics, mid-body/partial-header truncation,
zero/oversized `name_len`, non-regular entries with nonempty bodies, other
compression formats, decompressor failures and partial-output recovery, full
rootfs population, no-`/init` panic behavior, and general initramfs/log parity
remain open. This milestone does not claim universal malformed-archive or
concatenation parity.
