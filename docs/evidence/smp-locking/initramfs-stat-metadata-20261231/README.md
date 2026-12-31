# Initramfs stat metadata milestone

Candidate image: `11f17e25e4ed2c702a381b96394eb1e1edd9e759d3b8b1e1a76c62b954c739bb`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
File-producer commit: `1e73724569eb03682b7cf6e6d9c4cbbfd1d842d3`.

## Bounded implementation

The newc table now retains archive uid, gid, and mtime. Ordinary replacement
and successful hardlink creation update those fields on the shared inode, just
as the pinned fchown/fchmod/utime sequence does, including empty hardlink
bodies. `stat` populates those fields and derives block accounting with the
pinned `simple_getattr` rule: page-cache pages times eight 512-byte units on
the 4096-byte-page x86-64 configuration. Empty files have zero pages; a
4097-byte file has two pages and therefore 16 blocks.

The anonymous-superblock device allocator and inode ctime clock are separate
producers and are not synthesized. Their values remain zero in this bounded
model and are explicit DIFF-FAIL items, not full `struct stat` parity.

## Full-stat differentials

The original fixture (SHA-256 `e14ebc4c…`) was run on the pinned reference in
job `3aa86d83b3c0` and on this image in job `f8625f08981a`. All deterministic
fields match, including `nlink=3`, `mode=33188`, `size=6`, `blksize=4096`,
`blocks=8`, and zero archive atim/mtim. The reference reports `dev=3` and a
live `ctim`; Rust reports `dev=0` and zero `ctim`, so those two fields remain
DIFF-FAIL. Absolute inode numbers are allocator-specific.

A second fixture (`nonzero-fixture/`, SHA-256 `bb273db2…`) uses uid `123`, gid
`456`, mtime `789`, and a 4097-byte file. Reference job `8283d9e765ef` and Rust
job `d96f0fd458fe` both report those exact ownership/mtime values and
`blocks=16`. `dev` and `ctim` remain the same open mismatch. Raw receipts are
in `reference/`, `rust-meta/`, `nonzero-reference/`, and `nonzero-rust/`.

## Regression and full gates

- Workspace job `37c55e203201` passed **2,515 tests** across 410 result groups,
  with 0 failed and 0 ignored; staged-input identity was verified. See
  `workspace.log.gz` and `workspace-job.*`.
- Build job `a151cef21075` produced this image; `xtask verify` passed with the
  byte-exact round-trip in
  `dist/build-record-initramfs-stat-metadata-20261231.json` and `verify.log`.
- Q35 matrix job `30da2f21f096` passed **20/20 DIFF-PASS**, with eight
  first-attempt boots and no retries; raw evidence is in `matrix/`.
- The original hardlink and file-plus-socket controls were rerun on this image
  in jobs `9b44cfb30c03` and `ee30574fa16d`; all probed relations still match
  the pinned reference. Receipts are in `hardlink-regression/` and
  `socket-regression/`.
- The 28 firmware tests, 14 syscall tests in debug/release, the full net-core
  suite, target check, formatting, and host/payload Clippy checks pass. The
  existing decompressor/payload warnings remain; logs are `clippy-host.log`
  and `clippy-payload.log`.

This is a bounded metadata differential pass, **not** complete stat, VFS, or
general initramfs parity. Device allocation, ctime production, write/open
modes, general path resolution, non-regular lifecycle, links outside the
retained table, and full rootfs/general parity remain open. Mid-body/partial-
header truncation, other compression/concatenated streams, and no-init panic
behavior also remain open. The pre-change baseline is in `baseline.md` and
`rust-pre/`.
