# Final initramfs malformed-boundary milestone

Final image `2ec22ef85367d58205f8b733b30533b12f91fcb844bfda834f380dc7ad2ff50c`.
The reference pin is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Bounded operation

The firmware parser now validates all 13 newc hexadecimal header fields and
records the pinned parser state instead of collapsing every error to one
panic. It accepts clean EOF after a complete entry, distinguishes raw outer
archive boundaries from an already decompressed stream, reports
`broken padding` only when a nonzero following header is left unaligned, and
retains the already extracted file table and archive length on errors.
Unterminated regular and symlink names carry their archive location for the
pinned `pr_err` diagnostic.

The payload emits the name diagnostic at `KERN_ERR` and the external-initrd
`Initramfs unpacking failed: …` diagnostic at `KERN_EMERG`, then continues
with the retained files for the tested valid-`/init` cases. Capacity errors,
unsupported compression formats, and decompressor failures remain fail-loud.
This is not a claim of complete rootfs population or general initramfs parity.

## Differential evidence

Twenty raw/gzip cases match the pinned reference on the selected normalized
initramfs diagnostics, `Run /init`, and orderly-shutdown observations:

- six raw core cases: valid input, clean EOF, `070707`, damaged header,
  unterminated name, and non-`0` bad magic;
- three raw unaligned-padding cases and three raw EOF-padding controls;
- four gzip core cases and three gzip unaligned-padding cases;
- the existing bad-CRC control.

The reference executions are real pinned Q35 boots. The earlier candidate's
padding mismatch is retained in the historical root evidence; the final
padding cases pass on both sides. See `differential.json` for group identities
and log locations.

## Verification

- Focused firmware tests: **13 passed** in debug and release.
- Final workspace job `b046b2a6a528`: **2,493 passed**, zero failed and zero
  ignored across 409 result groups, with exact staged-input identity.
- Final Q35 matrix job `8138ee8c5158`: **20/20 DIFF-PASS**, all eight boots on
  attempt 1 and no retries. Raw records are under `matrix-final/`.
- `xtask verify` and the build's byte-exact image round-trip pass; see
  `build-record.json` and `verify.log`.
- rustfmt passes. Firmware and printk Clippy complete; the payload retains the
  same 50 warning lines as the prior baseline and has no new firmware or
  printk diagnostic.

## Remaining open gates

The following are not closed by this milestone:

- Mid-file-body and partial-header truncation. The reference can retain a
  partial `/init` and later report `No working init found`, or reach the VFS
  root panic; Rust still takes its model panic at unpack. Zero-only/no-init
  input also retains a different later panic path.
- Trailing junk and concatenated archives, zero/oversized `name_len`, and
  non-regular entries with nonempty bodies.
- Other compression formats, decompressor failures, and partial-output
  recovery after a decompressor error.
- Full rootfs object creation, dynamic storage, no-`/init` VFS panic behavior,
  and general initramfs/log parity.

The raw open-truncation reference and final Rust logs are preserved in
`open-truncation-reference/` and `open-truncation-rust/`.
