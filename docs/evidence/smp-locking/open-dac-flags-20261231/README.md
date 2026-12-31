# Init `open(2)` DAC Permissions & Flag Normalization (`open-dac-flags-20261231`)

## Upstream Contract

- `fs/open.c:1184-1315,1425-1431` (`build_open_how`, `build_open_flags`,
  `SYSCALL_DEFINE3(open)` with `force_o_largefile()`).
- `include/linux/fcntl.h:10-14` (`VALID_OPEN_FLAGS`),
  `include/uapi/asm-generic/fcntl.h` (`O_*` flags),
  `include/linux/fs.h:3578` (`ACC_MODE(x) = "\004\002\006\006"[(x)&O_ACCMODE]`).
- `fs/namei.c:4237-4310,4788-4850` (`may_open`, `generic_permission`,
  `inode_owner_or_capable`, `do_open`).

## Security Vulnerability & ABI Mismatches Fixed

1. `InitSyscallSink::open` performed no DAC permission check (`generic_permission`)
   and no `O_NOATIME` ownership check (`inode_owner_or_capable`), allowing an
   unprivileged task (UID 1000) to read root-only `0600` files and write or
   truncate (`O_RDONLY | O_TRUNC`, `O_WRONLY`, `O_RDWR`, `O_ACCMODE`) root-owned
   `0644` and owner-`0444` files to zero bytes.
2. `InitSyscallSink::open` rejected `flags > u32::MAX` and any flag bit outside
   `O_ACCMODE | O_TRUNC | O_APPEND | O_LARGEFILE` with `-ENOSYS`, instead of
   narrowing `flags` to C `int`, masking unknown bits with `VALID_OPEN_FLAGS`,
   rejecting `O_DIRECTORY | O_CREAT` with `-EINVAL` before path lookup,
   returning `-ENOTDIR` for `O_DIRECTORY` on regular files, returning `-EEXIST`
   for `O_CREAT | O_EXCL` on existing files, and accepting `O_CLOEXEC`,
   `O_NONBLOCK`, `O_NOCTTY`, `O_NOFOLLOW`, `O_DIRECT`, `O_SYNC`/`O_DSYNC`,
   `O_CREAT` (on existing files), and `O_NOATIME`.

Added `fs_core::open::{normalize_open_flags, acc_mode_from_open_flags,
check_regular_open}` plus the pinned `VALID_OPEN_FLAGS` constants and wired
`InitSyscallSink::open` through them with `f_current_cred()`.

## Live Differential Verification

The same static no-SSE x86-64 `/init` ELF ran 21 cases (root flags + non-root
UID/GID 1000 DAC checks and post-open `stat` sizes on `/pub`, `/ro`, `/rw`) on
pinned Linux `v7.3.9` (`bzImage`) and Ferrinux on pinned QEMU 11.1.4:

- **Pinned Linux** (`probe-before-b9c7062ef22a.json.gz`, `probe-before.tar.gz`):
  `OPN=I+++TX+++EEEEEP+E+ -22,3,3,3,-20,-17,3,3,3,-13,-13,-13,-13,-13,-1,3,-13,3,6,8,0`
- **Before fix (`d3395ebb`)** (`probe-before-b9c7062ef22a.json.gz`):
  `OPN=YYYYYYYY++++++YY++ -38,-38,-38,-38,-38,-38,-38,-38,3,3,3,3,3,3,-38,-38,3,3,0,0,0`
- **Candidate (`1bb8e03d…`)** (`probe-after-b5dc8e926924.json.gz`, `probe-after.tar.gz`):
  `OPN=I+++TX+++EEEEEP+E+ -22,3,3,3,-20,-17,3,3,3,-13,-13,-13,-13,-13,-1,3,-13,3,6,8,0` (21/21 exact match).

## Gates

- `rustfmt --check` and `cargo clippy --locked -p fs-core --tests -- -D warnings`: pass.
- `fs-core` tests (`build-and-unit-logs.tar.gz` -> `debug.log`, `release.log`,
  `debug-open.log`, `release-open.log`): all tests pass in debug and release
  (`open.rs` 6/6 including 2 new tests).
- Kernel build & verify (`build-475dd44c77be.json.gz`,
  `dist/build-record-open-dac-flags-20261231.json`): image SHA-256
  `1bb8e03d46d4b8d9686a6130bb5d50512403e304d46b59c24e83017e6e638f69`.
- Workspace tests (`workspace-be5ac5126f49.json.gz`, `workspace.log.gz`):
  2611 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`matrix-d79bc8a0329b.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries).

## Remaining Gaps

Creating new initramfs files (`O_CREAT` on missing paths), `O_PATH`,
`O_TMPFILE`, `O_EMPTYPATH`, directory opening, `FD_CLOEXEC` enforcement across
`execve`, and full VFS/LSM hooks remain open.
