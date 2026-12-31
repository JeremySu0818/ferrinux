# Initramfs hardlink milestone

Candidate image: `f021092cd62728d1dcffa98b4ce7f2186151c7578c21e0b3c8362ff483046156`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Implemented bounded operation

The newc parser records archive identity and a table-owned current-inode
identity for regular files. Archive history supplies `(major, minor, ino)` plus
file-type matching and resets at `TRAILER!!!`; no second fixed-capacity link
table or C backend is used. Current inode IDs distinguish ordinary files that
reuse a header identity and files in different trailer epochs. Retained
regular-path link counts start at one and increase only after a successful
`init_link`.

`nlink < 2` follows the ordinary open/truncate path, while `nlink >= 2` uses the
pinned `maybe_link` sequence. Successful links share the source path's current
inode and subsequent non-empty body writes. Empty bodies preserve existing
contents. The pinned `clean_path(collected, 0)` destination cleanup is performed
before `init_link`, including when the later link fails. A failed link leaves the
destination removed, opens no file, and skips body/checksum processing.
Non-regular type cleanup is independent of link count.

The implementation covers stable hardlink groups, device-number mismatches,
trailer epochs, zero link counts, ordinary header-identity reuse, failed/missing
sources, existing destinations, and replacement of a source path after its hash
entry was created. Firmware reads through `fw_get_filesystem_firmware` are
covered for raw and gzip archives. Non-regular VFS lifecycle, links outside the
retained regular-file table, and full rootfs metadata/lifetime remain outside
this bounded model.

## Focused verification

- All 27 firmware integration tests pass in debug and release, including raw and
  gzip firmware-consumer cases, current-inode/link-count relations, trailer
  epoch isolation, and failed-link CRC handling.
- `cargo fmt --check -p kernel-firmware` passes. kernel-firmware Clippy passes
  with only the existing decompressor lint warnings.
- Build job `fe055f608c01` produced image `f021092c…`; `xtask verify` passes
  with the byte-exact payload round-trip recorded in
  `dist/build-record-initramfs-hardlink-identity-20261231.json` and
  `verify-identity.log`.

## Reference and live rootfs result

The completion-marked reference boot job `3bb166a17d52` passed and produced:

```
/a     ino=5 nlink=3 size=6  data=second
/b     ino=5 nlink=3 size=6  data=second
/empty ino=5 nlink=3 size=6  data=second
/old   ino=6 nlink=2 size=3  data=new
/x     ino=6 nlink=2 size=3  data=new
/replace ino=8 nlink=2 size=4 data=last
/new   ino=8 nlink=2 size=4  data=last
```

The absolute inode numbers are allocator-specific observations, not constants to
copy into production. The important pinned relations are shared content, shared
inode identity, and link counts.

The Rust boot job `07ce2a7dc1ca` used the same archive and passed the harness
shutdown check, but its raw output is `/a ERROR`, `/b ERROR`, `/empty ERROR`,
`/old ERROR`, `/x ERROR`, `/replace ERROR`, and `/new ERROR`. Rust's syscall
subset does not currently provide the `stat`, `open`, and `read` file producer
needed to expose those paths. This is a **live rootfs DIFF-FAIL**, not a
hardlink parity pass. The parser and firmware-consumer regressions remain valid
independently of that missing producer.

## Full gates for this candidate

- Workspace job `698bc60fe8d9` passed **2,511 tests** across 409 result groups,
  with 0 failed and 0 ignored; its staged-input identity was verified. The
  original compressed log and receipt are `workspace-identity.log.gz` and
  `workspace-identity-job.*`.
- Q35 matrix job `6cdcd283f638` passed **20/20 DIFF-PASS**, with all eight boots
  on attempt 1 and no retries; raw comparisons are under `matrix-identity/`.
- The superseded image `edb19e97…` and its receipts are retained under
  `attempts/pre-identity-review/`; they are not evidence for this candidate.

Earlier probe attempts are preserved under `attempts/`; they include the
NUL-termination fixture error, an SSE-alignment panic in the probe, and the
missing completion marker. They are not implementation parity evidence.
