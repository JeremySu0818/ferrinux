# O_PATH open flow and mode transition — 2026-12-30

## Contract and counterexample

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` implements
`do_o_path` as a path lookup followed by `vfs_open` (`fs/namei.c:4973-4982`).
`do_dentry_open` handles `O_PATH` by installing `FMODE_PATH | FMODE_OPENED |
FMODE_NONOTIFY` and returning success (`fs/open.c:947-952`). `path_openat`
returns the file only when `FMODE_OPENED` is present; otherwise it performs
`fput_close` and returns `-EINVAL` (`fs/namei.c:5008-5021`).

The Rust `do_o_path` previously updated `f_path` and invoked the callback
directly, bypassing `vfs_open` and its opened-mode transition. The O_PATH arm
of `path_openat` also invoked the special callback without performing that
lookup/open sequence. With a valid path and a successful open callback, the
Rust code therefore returned `-EINVAL` and released the file instead of
returning the opened handle.

The fix routes `do_o_path` through `vfs_open` and makes the O_PATH arm of
`path_openat` use that same sequence. `vfs_open` now installs the complete
O_PATH mode `FMODE_PATH | FMODE_OPENED | FMODE_NONOTIFY` on success. Tmpfile
handling is unchanged. The old special-dispatch test expectation of `-EINVAL`
encoded the defective behavior; it was corrected from the pinned source and
now covers successful O_PATH opening and open-failure cleanup.

## Verification

- Focused `path_openat` and backed-table tests: **5 + 8 = 13 passed**.
  A source-only reversal of the fix failed the direct O_PATH mode assertion
  and the `path_openat` success case (`baseline.log.gz`); restoring the fix
  passed all 13 again (`restored.log.gz`).
- Complete `fs-core` suite: **192 passed, 0 failed, 0 ignored** in debug and
  release (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise: **2114 passed, 0 failed, 0 ignored**
  (`exercise.log.gz`).
- `cargo clippy --locked -p fs-core --all-targets`: clean
  (`clippy.log.gz`).
- Payload build and `xtask verify`: passed. Image SHA-256:
  `0a63ea795f0fe2ce616ad5e96980cbda3435f14b8280618d11c1a6bbb0a85dbc`
  (`payload-build.log.gz`, `payload-verify.log.gz`, `build-record.json`).
- Pinned QEMU matrix: **20/20 passed**, with all eight boots reaching the model
  and all 20 comparison verdicts `DIFF-PASS` (`matrix/`, `qemu.log.gz`). Raw
  serial logs are byte-preserving `.log.gz` files.

The earlier failed-`fput` cleanup regression remains passing. The new tests
also verify that an O_PATH open failure releases the allocated file and that
the tmpfile not-opened path retains its cleanup behavior.

## Remaining gates

This is an O_PATH open-flow correction, not a completion of file-table or
pool lifecycle work. Whole-slab pool release policy, other stale-handle
consumers, dynamic registry storage and destruction/ID reuse, the full
149-test SLUB SMP Miri group, and live SMP/IRQ/hotplug remain open. No fresh
Miri result is claimed. The scratch `check_docs.py` limitation is recorded in
`docs/evidence/freeptr-offset-20261230/README.md`.
