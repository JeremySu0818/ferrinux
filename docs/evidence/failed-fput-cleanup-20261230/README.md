# Failed file cleanup must not be hidden — 2026-12-30

## Contract and counterexample

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` calls `fput` during
`dentry_open` error cleanup (`fs/open.c:1122-1128`) and during `path_openat`
error/not-opened cleanup (`fs/namei.c:4985-5090`). The C `fput` interface has
no failure return. The Rust `FileStore::fput` boolean instead exposes an
invariant violation when the handle or backing record cannot be released.
The existing epoll rollback already treats that condition as a model
invariant violation and asserts.

The Rust `dentry_open` and both `path_openat` cleanup branches previously
ignored a false `fput` result. With a newly allocated backed file whose record
count was safely corrupted to zero, an open error returned the original errno
while leaving the handle slot and pool object allocated. The fix asserts on
failed cleanup, making the violation visible instead of hiding a leak. Valid
calls retain their original errno and cleanup behavior.

The regression in `rust/fs/core/tests/slab_file_table_tests.rs` drives the
real `dentry_open` and `path_openat` production callers with a real
`SlabFileTable`/`BackedObjectPool`. It covers the dentry error path, path-walk
error, and `O_PATH` not-opened path. After the expected panic, it verifies the
handle and object remain owned, restores the record through the public update
API, and successfully retries the same free. No production test hook or unsafe
alias is used.

## Verification

- Focused backed-pool regression: **1 passed**, covering all three cleanup
  paths and repair/retry.
- Complete `fs-core` suite: **192 passed, 0 failed, 0 ignored** in debug and
  release (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise: **2114 passed, 0 failed, 0 ignored**
  (`exercise.log.gz`).
- `cargo clippy --locked -p fs-core --all-targets`: clean
  (`clippy.log.gz`).
- Payload build and `xtask verify`: passed. Image SHA-256:
  `f03eddbe5451b073c3e469c3d778581c611bd39572e5590c34633e2c38f7aede`
  (`payload-build.log.gz`, `payload-verify.log.gz`, `build-record.json`).
- Pinned QEMU matrix: **20/20 passed**, with all eight boots reaching the model
  and all 20 comparison verdicts `DIFF-PASS` (`matrix/`, `qemu.log.gz`). Raw
  serial logs are byte-preserving `.log.gz` files.

## Remaining gates

This repairs cleanup-error visibility only. It does not choose or prove the
whole-slab pool release policy, multi-slab growth, cache flags, consumer-side
buddy-failure injection, or all stale-handle consumers. Dynamic registry
storage and destruction/ID reuse, the full 149-test SLUB SMP Miri group, and
live SMP/IRQ/hotplug remain open. No fresh Miri result is claimed. The scratch
`check_docs.py` limitation is recorded in
`docs/evidence/freeptr-offset-20261230/README.md`.
