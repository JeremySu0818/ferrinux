# Initramfs hardlink milestone

Candidate image: `edb19e976e0e4cd3034b539fdcefb05e7d3c8e574476270dc7130d402142efe2`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Implemented bounded operation

The newc parser now records inode identity and hardlink-group membership for
regular files. Archive history supplies `(major, minor, ino)` plus file-type
matching and resets at `TRAILER!!!`; no second fixed-capacity link table or C
backend is used. `nlink < 2` follows the ordinary open/truncate path, while
`nlink >= 2` uses the pinned `maybe_link` sequence. Successful links share the
source path's current inode and subsequent non-empty body writes. Empty bodies
preserve existing contents. The pinned `clean_path(collected, 0)` destination
cleanup is performed before `init_link`, including when the later link fails.
Non-regular type cleanup is independent of link count.

The implementation covers stable hardlink groups, device-number mismatches,
trailer epochs, zero link counts, failed/missing sources, existing destinations,
and replacement of a source path after its hash entry was created. Firmware
reads through `fw_get_filesystem_firmware` are covered for raw and gzip archives.
Non-regular VFS lifecycle and unobserved path corners remain outside this bounded
model.

## Focused verification

- All 24 firmware integration tests pass in debug and release, including raw and
  gzip firmware-consumer cases and the replacement-after-hash regression.
- `cargo fmt --check -p kernel-firmware` and kernel-firmware Clippy pass. The
  existing decompressor lint debt is unchanged.
- `xtask verify dist/ferrinux-mb1-x86_64.bin` passes with the byte-exact payload
  round-trip in `dist/build-record-initramfs-hardlink-20261231.json`.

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

The Rust boot job `58637f35c497` also passed the harness shutdown check, but its
raw output is `/a ERROR`, `/b ERROR`, `/empty ERROR`, `/old ERROR`, `/x ERROR`,
`/replace ERROR`, and `/new ERROR`. Rust's syscall subset does not currently
provide the `stat`, `open`, and `read` file producer needed to expose those paths.
This is a **live rootfs DIFF-FAIL**, not a hardlink parity pass. The parser and
firmware-consumer regressions remain valid independently of that missing
producer. Q35 matrix job `19459c7cad99` passed **20/20 DIFF-PASS**, with all
eight boots on attempt 1 and no retries; raw comparisons are under
`matrix-final/`. Full workspace job `f50b6a6e8033` passed **2,508 tests** across
409 result groups, with 0 failed and 0 ignored; its staged-input identity was
verified. The original compressed log and job receipt are `workspace-final.log.gz`
and `workspace-final-job.*`.

Earlier probe attempts are preserved under `attempts/`; they include the
NUL-termination fixture error, an SSE-alignment panic in the probe, and the
missing completion marker. They are not implementation parity evidence.
