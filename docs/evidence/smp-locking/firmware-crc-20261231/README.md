# Initramfs CRC milestone

Final image `45b6aef78e2a3a0e7aa06fe9877a7f613186491191181aa1a1ef118b580094bf`.

- A valid uncompressed `070702` archive boots on both the pinned reference and
  Rust with no checksum error and orderly init shutdown.
- A regular-file checksum mismatch produces `Initramfs unpacking failed: bad
  data checksum` on both sides, followed by orderly init shutdown. The
  pre-fix Rust panic/timeout is preserved in `rust-before-timeout.log`.
- Final workspace job `4d1daaf217d0`: **2,486 passed**, zero failed and zero
  ignored across 409 result groups. The original log exactly matches the
  staged Rust/tools inputs.
- Final Q35 matrix job `e28df750230b`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no retries. Raw logs, metadata, and
  comparisons are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`.

The parser accepts `070702`, verifies regular-file data checksums, and retains
the partial file and archive length on mismatch. The payload emits the pinned
checksum error and continues; other unpack errors remain fail-loud. Raw valid
and invalid archives, reference/Rust logs, and `differential.json` are preserved
here.

Other malformed archive forms, decompression failures, and general initramfs and
log parity remain open.
