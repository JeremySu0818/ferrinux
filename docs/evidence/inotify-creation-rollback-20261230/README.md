# Inotify creation rollback — 2026-12-30

Base scratch HEAD: `418a33774d33bb39f2a8478040119f72c5859a1d`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This is a bounded `do_inotify_init` creation failure-atomicity repair. The
source-derived contract and remaining representation gaps are in
`docs/design/inotify-creation-rollback.md`.

## Contract and counterexample

Pinned Linux allocates the inotify group before `anon_inode_getfd`, whose
`FD_ADD` reserves the fd before evaluating the anonymous file expression. On
preparation failure, the reserved fd is released before file/path cleanup and
the group is destroyed (`fs/notify/inotify/inotify_user.c:682-704`,
`fs/anon_inodes.c:275-305`, `include/linux/file.h:195-253`). The pseudo-dentry
comes from `alloc_file_pseudo` (`fs/file_table.c:402-438`).

The old Rust creation branch allocated the group, inode, ordinary dentry, and
file before reserving the fd, collapsed inode/dentry errors to `-ENFILE`, and
returned without unwinding those allocations. With an empty world and
`fds.nofile = 0`, it returned `-EMFILE` while retaining the new file and other
creation objects. Inode and dentry exhaustion returned `-ENFILE`; file exhaustion
left earlier allocations behind. The disposable baseline passes **3/7** tests
and fails all four new regressions (`baseline.log.gz`).

The fix introduces an owned `InotifyCreation` guard. It reserves the fd first,
tracks the group, inode, pseudo-dentry, file, and installation state, and on
error releases those resources in pinned order while preserving the original
errno. The private group-release helper requires an empty watch set. Successful
publication leaves the group and file alive; watch and mask behavior is unchanged.

## Completed verification

- New regressions cover fd, inode, dentry, and file exhaustion, complete cleanup,
  and successful retry. Fixed focused result: **7 passed, 0 failed, 0 ignored**
  in debug and release (`focused-debug.log.gz`, `focused-release.log.gz`).
- Complete `fs-core`: **209 passed, 0 failed, 0 ignored** in debug and release
  (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise: **2133 passed, 0 failed, 0 ignored**, exit
  0, with the staged inotify blob identities in the log header
  (`workspace-debug.log.gz`).
- Touched-file rustfmt check and `cargo clippy --locked -p fs-core --all-targets`
  passed (`rustfmt.log.gz`, `clippy.log.gz`).
- Payload build and `xtask verify` passed after the documented temporary target
  symlink workaround. The first attempt's hardcoded-path failure is retained as
  `payload-build-attempt1.log.gz`; the successful retry is `payload-build.log.gz`.
  Image SHA-256:
  `dee399488fe05e05e77d794e45d288ae579817c1c3f69aadad3ade98987f0030`
  (`payload-verify.log.gz`, `build-record.json`).

## QEMU verification

Tracked job `113551bdc46e` completed with exit 0 and **20/20** comparisons
(`pass=20 fail=0`). All eight final serial logs reach the model, and every final
metadata record names the same image SHA-256 above. `reg4096` and `flag4096`
each succeeded on attempt 2 after a retained PIT-flake timeout; all attempts are
preserved under `matrix/logs/attempts/`. The independent input review reports no
failures and checks raw-log copies, completion, image identity, and QEMU/machine/
CPU/memory/SMP/initramfs/append conditions for every boot
(`qemu-input-review.log.gz`). The runner summary is `qemu.log.gz`; explicit
regular-boot condition-equivalence receipts are under `conditions/`. The job was
ACKed after this evidence was preserved. No fresh Miri or payload-syscall
integration claim is made.

## Remaining gates

This repairs inotify creation/fd-allocation unwind only. Singleton anonymous-
inode behavior, `next_ino`, file-private group ownership and release, the fixed
16-group registry, watch delivery and locking, a payload syscall caller, dynamic
registry storage/destruction/ID reuse, pool release and stale handles, the full
149-test SLUB SMP Miri group, and live SMP/IRQ/hotplug remain open. No fresh Miri
result is claimed. The scratch `check_docs.py` invocation remains blocked by the
12 KiB startup limit; no documentation-index pass is claimed.
