# Initramfs duplicate-name milestone

Final image `7d9e3fb39396cdc711c3a7fb58ac11081aa5a79786d8dcd5fb6ac586f979e64a`.
The reference pin is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Bounded operation

For `nlink == 1`, a later regular entry with the same path replaces the prior
`FwFile` instead of appending a stale first match, matching the pinned
`clean_path`/`filp_open(..., O_TRUNC)` behavior. A later non-regular entry at
the same path removes the stale regular candidate, and a subsequent regular
entry can recreate it. Replacement does not consume another table slot.
Hardlink/inode identity and `nlink > 1` transitions remain outside this bounded
path and are not claimed.

## Differential evidence

Raw and gzip duplicate-`/init` archives match the pinned reference after the
fix. The pre-fix Rust logs run the first `initramfs init started` marker; the
reference and fixed Rust both run the second `secondxxx init started` marker
and reach orderly shutdown. Host regressions also cover duplicate replacement,
non-regular removal, and re-creation. See `differential.json` and the raw logs.

## Verification

- Focused firmware tests: **16 passed** in debug and release.
- Workspace job `b0f3828b6e6d`: **2,496 passed**, zero failed and zero ignored
  across 409 result groups, with exact staged-input identity.
- Q35 matrix job `2ab25c135fea`: **20/20 DIFF-PASS**, all eight boots on attempt
  1 and no retries. Raw records are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see
  `build-record.json`, `build-command.txt`, and `verify.log`.
- rustfmt passes. Firmware and payload Clippy complete with the existing
  50-warning payload baseline and no new firmware diagnostic.

## Remaining open gates

Hardlink/inode identity and `nlink > 1` transitions, mid-body/partial-header
truncation, zero/oversized `name_len`, non-regular entries with nonempty bodies,
other compression formats, decompressor failures and partial-output recovery,
full rootfs population, no-`/init` panic behavior, and general initramfs/log
parity remain open.
