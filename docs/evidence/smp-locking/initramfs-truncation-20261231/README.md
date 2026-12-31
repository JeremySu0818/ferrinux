# Initramfs clean-EOF truncation and allocation metadata

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Final image: `2e7d381720ec0456664e7ba8ba8308efa6bbccacd61afc1776d17182d78f1c54`.

## Bounded implementation

The newc parser now follows the pinned clean-EOF collection boundaries. EOF
during a header or aligned name returns success with earlier entries intact and
creates no new file. A complete name with missing alignment padding follows the
same rule. A partial regular-file body retains the declared size, copies the
available prefix, and leaves the unread destination bytes zero-filled. Complete
bodies with missing final padding remain readable. Raw and gzip unpack paths
share the same destination finalization.

`FwTable.archive_len` is the logical initialized archive length. The unpack
caller extends the existing initramfs byte array only after checking its
capacity; an immutable direct parse can retain partial-body metadata but cannot
initialize the unread tail, and firmware consumers reject an out-of-bounds
slice instead of reading it. Destination-capacity failure is checked before
publication for an ordinary partial body. Hardlink capacity checks follow the
actual copy decision, so a failed link retains its pinned cleanup behavior.

Tmpfs block accounting now uses the allocated prefix rather than declaring
pages from size alone. Parsing records only copied bytes as allocated; successful
writes extend that prefix, and truncation shrinks or preserves it without
allocating a growth hole. This is the bounded contiguous-extent model, not a
general sparse-page allocator.

## Verification

- Final staged workspace exercise
  `workspace-final/RUN.log.gz`: **2,530 passed**, 412 result groups, 0 failed,
  0 ignored. The original log and `validation.json` are preserved. Release
  firmware tests also passed 36 firmware cells and 4 extent cells.
- Build job `76ee13ed6c42` and independent `xtask verify` produced the final
  image above. See `build-final/` and
  `dist/build-record-initramfs-truncation-final-20261231.json`.
- Seven exact live reference/Rust probe comparisons pass in `differential/`:
  partial header, partial name, complete name with missing padding, zero-, two-,
  and four-byte partial bodies, and the complete-body control. The zero prefix
  returns `0000000000` with `size=5` and `blocks=0`; the two- and four-byte
  prefixes return `6669000000` and `6669727300` with `blocks=8`; the complete
  control returns `6669727374` with `blocks=8`. Header/name cases return
  `STAT_RC:-2` and `OPEN_RC:-2`.
- Q35 matrix job `4186443e1cf4`: **20/20 DIFF-PASS**, eight boots reached the
  model on attempt one, no retries, and every metadata image hash matches the
  final image. See `matrix-final/`.
- Prior live consumers were rechecked on the same image in `regressions/`:
  write-mode job `c674193da13b` and mode-3 job `c148b86197fc` are exact
  `PROBE-DIFF-PASS`; hardlink job `b40697c19069` matches after normalizing only
  allocator-specific inode numbers; full-stat job `edf6e924b79c` matches every
  deterministic field, including `dev=3` and `blocks=8`, with only inode and
  execution-time ctime excluded.

## Scope and open gates

This is a bounded clean-EOF newc and allocation-metadata differential, **not**
complete malformed-archive, VFS, sparse-storage, full `struct stat`, or general
rootfs parity. Other compression/concatenated streams, non-regular lifecycle,
links outside the retained table, general path resolution, dynamic storage/IDA,
production RCU, the NPROC geometry conflict, and no-init panic behavior remain
open. The fixed 64 KiB initramfs destination and contiguous allocation model
remain explicit bounds.

Pre-fix timeouts, the superseded `12bc1f94…` candidate (including its zero-prefix
`blocks=8` mismatch), and truncated boot-window attempts are retained under
`attempts/`; they are not final differential evidence. Reference logs, fixtures,
probe sources, raw Rust logs, comparisons, and retry ledgers are preserved in the
adjacent directories.
