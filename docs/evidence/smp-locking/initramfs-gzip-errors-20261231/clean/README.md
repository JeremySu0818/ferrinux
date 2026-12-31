# Initramfs gzip-error milestone

Final image `969eb871d6e0b6e1510fde3174a0c85b00a2ca01384f626fea5b0b580862a0ba`.
The reference pin is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Bounded operation

The decompressor now exposes partial inflate/gzip results: the valid output
prefix is retained alongside the original error class. The initramfs caller
parses that prefix and emits the pinned inner diagnostic instead of discarding
the output on error. Gzip recognition starts with `1f 8b`, so a bad compression
method also reaches the pinned `Not a gzip file` path. Parser failures already
recorded retain precedence; capacity errors remain fail-loud.

## Differential evidence

- Truncated DEFLATE: both sides emit `read error`, retain `/init`, run it, and
  reach orderly shutdown.
- Short header and bad compression method: both emit `Not a gzip file`.
- Structural DEFLATE corruption: both emit `uncompression error`.

The no-init cases retain a different later Rust model panic instead of the
reference VFS root panic; that later path is not claimed. The intermediate
bad-CM attempt and the earlier formatting-churn run are preserved separately
from this cleaned result. See `comparison.txt` and `differential.json`.

## Verification

- Decompressor tests: **16 passed** in debug and release.
- Firmware tests: **17 passed** in debug and release.
- Workspace job `15c409668482`: **2,498 passed**, zero failed and zero ignored
  across 409 result groups, with exact staged-input identity.
- Q35 matrix job `619c13ac267e`: **20/20 DIFF-PASS**, all eight boots on attempt
  1 and no retries. Raw records are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see
  `build-record.json`, `build-command.txt`, and `verify.log`.
- rustfmt passes for `kernel-firmware` and `kernel-x86-64`. The decompressor
  crate's pre-existing whole-file formatting debt is recorded in
  `formatting-note.txt`; existing lint debt remains and no new firmware
  diagnostic was introduced.

## Remaining open gates

Other compression formats, errors without a retained valid archive, partial
output with malformed newc state, concatenated compressed streams, hardlink
identity, mid-body/partial-header truncation, full rootfs population, no-init
panic behavior, and general initramfs/log parity remain open.
