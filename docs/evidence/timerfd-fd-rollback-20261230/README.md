# Timerfd creation rollback — 2026-12-30

Base scratch HEAD: `10b7834072bff6244de8b179c28a81e623545edf`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This is a bounded `timerfd_create` failure-atomicity repair, not closure of the
`files` obligation or of the payload's anonymous-inode model. The source-derived
contract and remaining representation gaps are in
`docs/design/timerfd-creation-rollback.md`.

## Contract and counterexample

Pinned Linux allocates the timerfd context before `FD_ADD`, reserves the fd
before evaluating the anonymous file expression, and uses a lookup-less
pseudo-dentry through `alloc_file_pseudo` (`fs/timerfd.c:424-470`,
`include/linux/file.h:162-253`, `fs/file_table.c:402-438`). On preparation
failure the reserved fd is released before the file/path/context cleanup.

The old Rust operation allocated the context, inode, dentry, and file before
reserving the fd, collapsed inode/dentry errors to `-ENFILE`, and returned
without unwinding those allocations. With `fds.nofile = 0`, Linux returns
`-EMFILE` without per-operation file objects; the old Rust path retained the
context, inode, dentry, and file. Inode and dentry exhaustion also returned
`-ENFILE` instead of `-ENOMEM`, and file exhaustion left earlier allocations
behind. The disposable `HEAD` archive with only the new tests failed **4/6**
regressions with those observations (`baseline.log.gz`).

The fix introduces an owned `TimerfdCreation` guard. It reserves the fd first,
tracks the context, inode, pseudo-dentry, file, and installation state, and on
every error releases those resources in pinned order while preserving the
original errno. Allocation errors are propagated instead of collapsed to
`-ENFILE`. Successful publication leaves the context and file alive.

## Completed verification

- New regressions cover fd, inode, dentry, and file exhaustion, complete cleanup,
  and successful retry. Fixed focused result: **6 passed, 0 failed, 0 ignored**
  in debug and release (`focused-debug.log.gz`, `focused-release.log.gz`).
- Complete `fs-core`: **197 passed, 0 failed, 0 ignored** in debug and release
  (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise on the formatted Rust inputs:
  **2119 passed, 0 failed, 0 ignored**, exit 0, with the staged snapshot recorded
  in the log header (`workspace-debug-retry.log.gz`). The first attempt exhausted
  tmpfs and is retained as `workspace-quota-attempt.log.gz`; the successful retry
  used an external `CARGO_TARGET_DIR`.
- Touched-file rustfmt check and `cargo clippy --locked -p fs-core --all-targets`
  passed (`rustfmt.log.gz`, `clippy.log.gz`).
- Payload build and `xtask verify` passed. Image SHA-256:
  `a09d8cccf5fe547f3eb4509828f26a027f1e629db595dcb74ffde8e996fc4424`
  (`payload-build.log.gz`, `payload-verify.log.gz`, `build-record.json`). The two
  earlier hardcoded-target lookup attempts are retained as
  `payload-build-path-attempt.log.gz` and
  `payload-build-stub-path-attempt.log.gz`.

## QEMU status

The first tracked QEMU attempt (`f6ea67300bd1`) finished with exit 1. All eight
boots reached the model completion marker (one allowed PIT retry), but its
comparison commands failed because this scratch checkout does not contain
`tests/golden/reference-*-boot.log` and `.meta` files. The raw
`FileNotFoundError` receipts and serial logs are retained in
`matrix-harness-failure/` and `qemu-harness-failure.log.gz`; this is a
harness/input failure, not a passing or failing timerfd differential.

Corrected job `49a76752be01` exited **0** and reported **20/20 DIFF-PASS** with
all eight boots reaching the model on the first attempt. The 20 comparison
receipts and eight serial logs are in `matrix/`; `qemu.log.gz` records the
matrix summary. The image SHA-256 remained
`a09d8cccf5fe547f3eb4509828f26a027f1e629db595dcb74ffde8e996fc4424` in every
per-boot metadata file. The matrix copied logs without `.meta`, so its regular
comparisons initially skipped condition equivalence. Supplementary explicit
metadata comparisons in `conditions/` pass every condition key for all four
regular boots. `qemu-input-review.log.gz` verifies byte-identical raw copies,
the image hash, QEMU 11.1.4, initramfs, machine/CPU/memory/SMP, and the expected
flag instrumentation command line for all eight boots. The job was ACKed only
after these receipts were preserved. This ACK binds the exact image artifact,
not the unrelated main-checkout HEAD or a committed timerfd source revision.

## Remaining gates

This repairs timerfd creation/fd-allocation unwind only. Singleton anonymous-
inode behavior, `next_ino` behavior, file-private context ownership and release,
timer semantics, a payload syscall caller, dynamic registry storage/destruction/
ID reuse, pool release/stale handles, the full 149-test SLUB SMP Miri group, and
live SMP/IRQ/hotplug remain open. No fresh Miri result is claimed.
