# Memfd creation rollback — 2026-12-30

Base scratch HEAD: `00001207df15687e9222a9b3c3d4e8015104f563`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This is a bounded `memfd_create` creation failure-atomicity repair. The
source-derived contract and remaining representation gaps are in
`docs/design/memfd-creation-rollback.md`.

## Contract and counterexample

Pinned Linux sanitizes flags and allocates the name before `FD_ADD` reserves the
fd and evaluates `memfd_alloc_file` (`mm/memfd.c:513-530`). The file setup uses
shmem or hugetlb storage and pseudo-file allocation (`mm/memfd.c:464-510`,
`mm/shmem.c:5899-5935`). On preparation failure, the fd/file guard unwinds and
the automatic name cleanup releases the name.

The old Rust creation branch allocated the inode, ordinary dentry, file, and a
`MemfdTable` entry before reserving the fd, collapsed inode/dentry errors to
`-ENFILE`, and returned without unwinding those allocations. With an empty world
and `fds.nofile = 0`, it returned `-EMFILE` while retaining the new file, inode,
dentry, and entry. Inode and dentry exhaustion returned `-ENFILE`; file exhaustion
left earlier allocations behind. A full 64-entry `MemfdTable` returned `Ok(0)`
without storing the new entry. The disposable baseline passes **2/7** tests and
fails all five new regressions (`baseline.log.gz`).

The fix introduces an owned `MemfdCreation` guard. It reserves the fd first,
tracks the inode, pseudo-dentry, file, private entry, and installation state, and
on error releases those resources in pinned order while preserving the original
errno. `MemfdTable::alloc_entry` fails with `-ENOMEM` at capacity instead of
silently publishing a file without its entry. Successful publication leaves the
entry and file alive; flag and seal computation is unchanged.

## Completed verification

- New regressions cover fd, inode, dentry, file, and full-registry exhaustion,
  complete cleanup, and successful retry. Fixed focused result: **7 passed, 0
  failed, 0 ignored** in debug and release (`focused-debug.log.gz`,
  `focused-release.log.gz`).
- Complete `fs-core`: **214 passed, 0 failed, 0 ignored** in debug and release
  (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise: **2138 passed, 0 failed, 0 ignored**, exit
  0, with the staged memfd blob identities in the log header
  (`workspace-debug.log.gz`).
- Touched-file rustfmt check and `cargo clippy --locked -p fs-core --all-targets`
  passed (`rustfmt.log.gz`, `clippy.log.gz`).
- External old/new probes are preserved as `probe-baseline.log.gz` and
  `probe-fixed.log.gz`; they independently show the old leaked allocations and
  the fixed cleanup, including full-registry `-ENOMEM`.
- Payload build and `xtask verify` passed using the documented temporary target
  symlink workaround. Image SHA-256:
  `23d6665da7b6c9ba396dd9cdbddf3bb9537cb1c8dfff83fc12fcc601edf95578`
  (`payload-build.log.gz`, `payload-verify.log.gz`, `build-record.json`).

## QEMU verification

The original job `5e27cb4a577e` was interrupted after a pipe payload build
overwrote the shared `dist/` image path. It was ACKed only as a failed harness run
(`exit -15`), not as a test pass; its review, runner, and attempt ledger are
preserved as `failed-run-review.log.gz`, `failed-runner.log.gz`, and
`failed-attempts.txt`.

Fresh recovery job `c0f101d61aaa` completed with exit 0 and **20/20** comparisons
(`pass=20 fail=0`) using the recovered original image at
`/tmp/opencode/memfd-original-23d6665da7b6c9ba396dd9cdbddf3bb9537cb1c8dfff83fc12fcc601edf95578.bin`.
All eight final serial logs reach the model, and every final metadata record names
the same image SHA-256 above. `flag4096` succeeded on attempt 2 after a retained
PIT-flake timeout; all attempts are preserved under `matrix/logs/attempts/`.
The independent input review reports no failures and checks raw-log copies,
completion, image identity, and QEMU/machine/CPU/memory/SMP/initramfs/append
conditions for every boot (`qemu-input-review.log.gz`). The runner summary is
`qemu.log.gz`; explicit regular-boot condition-equivalence receipts are under
`conditions/`. The recovery job was ACKed after this evidence was preserved. The
invalidated original matrix is not used as a pass.

## Remaining gates

This repairs memfd creation/fd-allocation unwind and full-registry publication
only. Shmem/hugetlb representation, `next_ino`, file-private seal ownership and
release, the fixed 64-entry registry, a payload syscall caller, dynamic registry
storage/destruction/ID reuse, pool release and stale handles, the full 149-test
SLUB SMP Miri group, and live SMP/IRQ/hotplug remain open. No fresh Miri result is
claimed. The scratch `check_docs.py` invocation remains blocked by the 12 KiB
startup limit; no documentation-index pass is claimed.
