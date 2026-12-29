# Signalfd creation rollback — 2026-12-30

Base scratch HEAD: `8b90409ce3ac0756181365bd07ac04eb7309c483`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This is a bounded `do_signalfd4` creation failure-atomicity repair. The
source-derived contract and remaining representation gaps are in
`docs/design/signalfd-creation-rollback.md`.

## Contract and counterexample

Pinned Linux allocates the signalfd context before `FD_ADD`, reserves the fd
before evaluating the anonymous file expression, and uses a lookup-less
pseudo-dentry through `alloc_file_pseudo` (`fs/signalfd.c:267-295`,
`include/linux/file.h:195-253`, `fs/file_table.c:402-438`). On preparation
failure, the reserved fd is released before file/path/context cleanup.

The old Rust creation branch allocated the context, inode, ordinary dentry, and
file before reserving the fd, collapsed inode/dentry errors to `-ENFILE`, and
returned without unwinding those allocations. With `fds.nofile = 0`, it returned
`-EMFILE` while retaining those objects. Inode and dentry exhaustion also
returned `-ENFILE`, and file exhaustion left earlier allocations behind. The
disposable baseline failed **4/6** signalfd tests (`baseline.log.gz`).

The fix introduces an owned `SignalfdCreation` guard. It reserves the fd first,
tracks the context, inode, pseudo-dentry, file, and installation state, and on
error releases those resources in pinned order while preserving the original
errno. Successful publication leaves the context and file alive. The existing
mask-update branch is unchanged.

## Completed verification

- New regressions cover fd, inode, dentry, and file exhaustion, complete cleanup,
  and successful retry. Fixed focused result: **6 passed, 0 failed, 0 ignored**
  in debug and release (`focused-debug.log.gz`, `focused-release.log.gz`).
- Complete `fs-core`: **205 passed, 0 failed, 0 ignored** in debug and release
  (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise: **2129 passed, 0 failed, 0 ignored**, exit
  0, with the staged signalfd blob identities in the log header
  (`workspace-debug.log.gz`).
- Touched-file rustfmt check and `cargo clippy --locked -p fs-core --all-targets`
  passed (`rustfmt.log.gz`, `clippy.log.gz`).
- Payload build and `xtask verify` passed. Image SHA-256:
  `022a0db46012d15b37cfa4e020069552a9282a354ddd3cd6c94e102afba5eb22`
  (`payload-build.log.gz`, `payload-verify.log.gz`, `build-record.json`).

## QEMU verification

Tracked job `b36001241104` completed with exit 0 and **20/20** comparisons
(`pass=20 fail=0`). All eight final serial logs reach the model, and every final
metadata record names the same image SHA-256 above. The first `flag2048` boot
timed out; its second attempt reached the model, and both attempts are retained
under `matrix/logs/attempts/`. The independent input review reports no failures
and checks raw-log copies, completion, image identity, and QEMU/machine/CPU/
memory/SMP/initramfs/append conditions for every boot (`qemu-input-review.log.gz`).
The runner summary is `qemu.log.gz`; explicit regular-boot condition-equivalence
receipts are under `conditions/`. The job was ACKed after this evidence was
preserved. No fresh Miri or payload-syscall integration claim is made.

## Remaining gates

This repairs signalfd creation/fd-allocation unwind only. Singleton anonymous-
inode behavior, `next_ino`, file-private context ownership and release, signal
delivery and mask-update locking, a payload syscall caller, dynamic registry
storage/destruction/ID reuse, pool release and stale handles, the full 149-test
SLUB SMP Miri group, and live SMP/IRQ/hotplug remain open. No fresh Miri result
is claimed. The scratch `check_docs.py` invocation remains blocked by the 12 KiB
startup limit; no documentation-index pass is claimed.
