# Initramfs mutable file write/open modes

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Final image: `939407aebab41db9b9e5a2392cc5a18224983efadc5850706ad5307c60dcbf18`.

## Bounded implementation

The firmware module now owns mutable inode extents in the existing initramfs
byte array. Original archive bytes remain at the front; modified extents are
allocated after them. Writes copy the current inode on first mutation, grow or
shrink extents with zero-filled gaps, move later modified extents without
invalidating unmodified archive offsets, and update every hardlink path's
offset, length, mtime, and ctime. Capacity and bounds checks precede mutation,
so failed operations preserve bytes, extent state, and metadata.

The init syscall sink accepts the bounded access modes, `O_APPEND`, `O_TRUNC`,
and `O_LARGEFILE`; modes 0 and 3 are read-only for writes, while modes 1 and 2
are writable. Descriptor reservation precedes truncation and is rolled back on
failure. The shared syscall dispatcher now routes non-null writes for regular
descriptors instead of retaining the serial-only `fd > 2` rejection. Serial
fd 1/2 output remains unchanged.

## Verification

- Workspace job `fdf252584914`: **2,523 passed**, 412 result groups, 0 failed,
  0 ignored. See `RUN-fix.log.gz`; the earlier `RUN.log.gz` is retained.
- Build job `742975240646` produced the image above. `build-fix/verify.log`
  records the independent `xtask verify` pass and `build-fix/build-record.json`
  records exact artifact hashes.
- Reference write job `a7b552a983c3` and mode-3 job `5d8e5e57b5a2` established
  position writes, append, truncate, read-only errors, and mode-3 behavior.
  Rust jobs `e23f2fb491ba` and `15f2ad9938dc` produced **PROBE-DIFF-PASS** for
  both complete probe streams in `differential/`.
- Full-stat jobs `153bbb84996e` and `ec29e452dd33` still match every bounded
  deterministic field, including `dev=3`. Hardlink job `26eecedcb87b` matches
  after normalizing only allocator-specific inode numbers; file/socket job
  `380f612e7f25` matches file fd `3`, socket fd `4`, `distinct=1`, and
  `read=6 data=second`. See `regressions/`.
- Q35 matrix job `c88d9412f795`: **20/20 DIFF-PASS**, eight boots reached the
  model on attempt one, no retries, and every metadata image hash matches the
  final image. Complete comparisons, raw logs, and retry ledger are in
  `matrix/`.

## Scope and open gates

This is a bounded regular-file write/open differential, **not** complete VFS,
general path resolution, non-regular lifecycle, dynamic storage, or general
initramfs parity. The extent store retains the model's 64 KiB byte-array
capacity and returns an observable error on exhaustion; unsupported open flags
remain explicit `ENOSYS` cases. Full IDA domain/synchronization, production
RCU, the NPROC geometry conflict, and other subsystem gates remain open.

Malformed-archive, marker-mismatch, and pre-dispatch `-EBADF` attempts are
retained under `attempts/`; they are not final differential evidence. Fixture
archives and probe sources are in `fixture/`.
