# Initramfs file producer milestone

Candidate image: `cf0cf3f5a4572d6559a9f559e1f34b7b91dbc7f89bbec1093ed9161d10d14fc9`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Parser commit: `ebcd31efb82a93df44b2b0eb5826ed2513cf0aec`.

## Bounded implementation

The init syscall sink now routes x86-64 `read` (0), `open` (2), and `stat` (4)
to an archive-backed regular-file producer. `UserStat` is the pinned 144-byte
x86-64 layout and is fully initialized before an unaligned user copy. Path
import checks every byte before reading and accepts the bounded regular-file
subset of the initramfs root. Opens are read-only; other open modes and file
writes are not simulated.

The init task owns a bounded descriptor table containing a copied `FwFile` and
current `f_pos`. Reads use checked archive extents, copy only the requested
remaining bytes, and advance the position after the copy. File and netlink
descriptors share lowest-free allocation: socket creation snapshots file-owned
fds as reservations, and close releases either owner without cross-talk.

## Live hardlink differential

The original hardlink archive (`1f3dbc7f…`) was run on the pinned reference in
job `3bb166a17d52` and on this image in job `4c1840b065ce`. Both produced all
seven paths with the same link counts, sizes, shared-inode groups, and data:

```
/a,/b,/empty:  nlink=3 size=6 data=second
/old,/x:       nlink=2 size=3 data=new
/replace,/new: nlink=2 size=4 data=last
```

The reference's absolute inode numbers were `5`, `6`, and `8`; Rust's were `1`,
`2`, and `4`. Those values are allocator-specific observations, not constants.
The shared identity relations and all other probed fields match. Raw logs and
job receipts are in `hardlink-reference/` and `hardlink-rust-final/`.

## File-plus-socket control

A separate fixture (`socket-fixture/`, archive SHA-256
`e8895393a786f0ecce1a86ede23c12d3e591977471e51d02791ca4c96c8ed33b`)
holds `/a` open while creating a netlink socket. Reference job `587ede4c591d`
and Rust job `8a5f4f7270cd` both produced:

```
file_fd=3
socket_fd=4
distinct=1
read=6 data=second
FD:done
```

This exercises descriptor coordination through the production syscall caller,
not just the netlink unit test. Raw receipts are in `socket-reference/` and
`socket-rust-final/`.

## Verification and remaining limits

- Workspace job `aaba4a782a96` passed **2,513 tests** across 410 result groups,
  with 0 failed and 0 ignored; staged-input identity was verified. See
  `workspace-final.log.gz` and `workspace-final-job.*`.
- Build job `68295c1bcda2` produced this image; `xtask verify` passed with the
  byte-exact round-trip in
  `dist/build-record-initramfs-file-producer-final-20261231.json` and
  `verify-final.log`.
- Q35 matrix job `e804e3533117` passed **20/20 DIFF-PASS**, with eight
  first-attempt boots and no retries; raw evidence is in `matrix-final/`.
- The 27 firmware tests, 13 syscall tests in debug/release, the full net-core
  suite including descriptor reservation, target check, formatting, and Clippy
  checks pass. Clippy retains the existing decompressor/payload warnings; the
  final log is `clippy-final.log`.
- The preceding image `48e202c9…` and its receipts are retained under
  `attempts/pre-lint-fix/`; they are not evidence for this candidate.

This is a bounded live differential pass for the probed file and hardlink
relations, **not** full VFS or complete `struct stat` parity. Ownership,
timestamps, block accounting, write/open modes, general path resolution,
non-regular VFS lifecycle, links outside the retained regular-file table, and
full rootfs/general initramfs parity remain open. Mid-body/partial-header
truncation, other compression/concatenated streams, and no-init panic behavior
also remain open.
