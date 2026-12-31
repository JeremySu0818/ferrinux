# Initramfs ctime milestone

Candidate image: `7ddb22fa116d5766cef6dd609f686e7ce2b7b64436c2cf3701c9767a0f6453e0`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Metadata commit: `197e9e830fd8d11f1c6634a9e8ea2132747f421f`.

## Bounded implementation

The initramfs table now has an optional real-time clock callback. The payload
installs `initramfs_ctime`, which reads `F6C_TK` through
`timekeeping::ktime_get_real_ts64` before unpacking. Each inode mutation captures
one timestamp and shares it across the inode group, including hardlink creation,
ordinary replacement, and unlink of a path with remaining links. `stat` reports
that captured ctime instead of zero.

The anonymous-superblock device allocator is a separate producer and remains
unimplemented. Its value is still zero and is an explicit DIFF-FAIL; no device
number is copied from the reference probe.

## Live differentials

The original full-stat fixture was run on the pinned reference in job
`251ce7c559ee` and on this image in job `d8d9818fbb21`. All deterministic fields
match, including `nlink=3`, `mode=33188`, `size=6`, `blksize=4096`, `blocks=8`,
and zero archive atim/mtim. Both report ctime second `1798701372`; nanoseconds
are `754999995` versus `390159561`, an expected execution-timing difference.
The reference reports `dev=3` while Rust reports `dev=0`, which remains
DIFF-FAIL. Raw receipts are in `reference-baseline-live/` and `rust-baseline/`.

The nonzero fixture (SHA-256 `bb273db2…`) was run on the pinned reference in job
`adc77c6cb2c4` and on this image in job `58f194a82964`. Both report uid `123`,
gid `456`, mtime `789`, size `4097`, `blocks=16`, and ctime second `1798701390`.
Nanoseconds differ with execution timing; `dev` remains the open mismatch. Raw
receipts are in `reference-nonzero-live/` and `rust-nonzero/`.

## Regression and full gates

- Workspace job `09fdfbe53dc1` passed **2,515 tests** across 410 result groups,
  with 0 failed and 0 ignored; staged-input identity was verified. See
  `workspace.log.gz` and `workspace-job.*`.
- Build job `9f02f510b7a0` produced this image; `xtask verify` passed with the
  byte-exact round-trip in
  `dist/build-record-initramfs-ctime-20261231.json` and `verify.log`.
- Q35 matrix job `ddda47942cd9` passed **20/20 DIFF-PASS**, with eight
  first-attempt boots and no retries; raw evidence is in `matrix/`.
- Hardlink and file-plus-socket controls were rerun in jobs `f1f5e91397fa` and
  `af7ccad26c52`; all probed relations still match the pinned reference. Receipts
  are in `hardlink-regression/` and `socket-regression/`.
- The 28 firmware tests, 14 syscall tests in debug/release, the full net-core
  suite, target check, formatting, and host/payload Clippy checks pass. Existing
  decompressor/payload warnings remain in `clippy-host.log` and
  `clippy-payload.log`.

This is a bounded live-clock and metadata differential pass, **not** complete
stat, VFS, or general initramfs parity. Anonymous-superblock device allocation,
write/open modes, general path resolution, non-regular lifecycle, links outside
the retained table, and full rootfs/general parity remain open. Mid-body/partial-
header truncation, other compression/concatenated streams, and no-init panic
behavior also remain open.
