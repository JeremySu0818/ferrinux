# Pipe fd-allocation rollback — 2026-12-30

## Contract and counterexample

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` implements
`__do_pipe_flags` as pipe-file creation followed by two fd allocations
(`fs/pipe.c:1065-1097`). The first allocation failure goes through
`err_read_pipe`, which calls `fput` on both files. The second failure goes
through `err_fdr`, releases the first reserved fd, and then follows the same
file cleanup. `create_pipe_files` uses `alloc_file_pseudo`, hence a
lookup-less pseudo-dentry (`fs/pipe.c:1027`, `fs/file_table.c:402-438`).

The Rust implementation used an ordinary dentry and propagated fd-allocation
errors without releasing the pipe files, inode, dentry, or reserved fd. With
`RLIMIT_NOFILE=0` and `RLIMIT_NOFILE=1`, Linux returns `-EMFILE` with the
complete pipe allocation unwound. Rust returned the same errno while leaving
resources allocated, and the second case could also leave the first reserved
fd behind.

The fix introduces an owned `PipeCreation` rollback guard. It tracks both file
handles, the pseudo-dentry, inode, reserved/installed fds, and installation
state. Every error releases those resources exactly once and preserves the
original error. The pseudo-dentry is now allocated with `d_alloc_pseudo`, so
its zero-count release matches the pinned identity and permits clean retry.

## Verification

- New regression `pipe_fd_allocation_failure_releases_and_retries` covers
  `nofile=0` (first allocation failure) and `nofile=1` (second allocation
  failure), checks complete cleanup, then restores the limit and successfully
  retries with fresh pipe, inode, dentry, and fd identities.
- A source-only baseline reversal failed the new regression because file
  objects remained allocated (`baseline.log.gz`). The restored fix passes all
  three pipe tests (`restored.log.gz`).
- Complete `fs-core` suite: **193 passed, 0 failed, 0 ignored** in debug and
  release (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise on the rustfmt-formatted inputs: **2115 passed, 0 failed, 0 ignored**
  (`exercise-formatted.log.gz`).
- `cargo clippy --locked -p fs-core --all-targets`: clean
  (`clippy.log.gz`).
- Payload build and `xtask verify`: passed. Image SHA-256:
  `21ec28eaa961e9eceddb85688888f27701c07975637b672b7fe50fb28ae14734`
  (`payload-build.log.gz`, `payload-verify.log.gz`, `build-record.json`).
- Pinned QEMU matrix: **20/20 passed**, with all eight boots reaching the model
  and all 20 comparison verdicts `DIFF-PASS` (`matrix/`, `qemu.log.gz`). Raw
  serial logs are byte-preserving `.log.gz` files.

## Remaining gates

This repairs the pipe creation/fd-allocation unwind only. Other creation
paths with later fallible steps, whole-slab pool release policy, additional
stale-handle consumers, dynamic registry storage and destruction/ID reuse,
the full 149-test SLUB SMP Miri group, and live SMP/IRQ/hotplug remain open.
No fresh Miri result is claimed. The scratch `check_docs.py` limitation is
recorded in `docs/evidence/freeptr-offset-20261230/README.md`.
