# Epoll creation rollback evidence — 2026-12-29

Base HEAD: `5c1304496c78816b6a4276f5499832523c9bf62e`

Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

This is a bounded `do_epoll_create` failure-atomicity repair, not closure of
`files` or of the payload's anonymous-inode model. See
`docs/design/epoll-creation-rollback.md` for the source-derived contract and
remaining representation gaps.

## Commands

The pre-fix run used a disposable `git archive HEAD rust` export with only the
new regression file added:

```sh
CARGO_TARGET_DIR=/tmp/opencode/epoll-before-target \
  cargo test --locked -p fs-core --test epoll_rollback
```

The fixed-tree commands were:

```sh
cargo test --locked -p fs-core --test epoll_rollback
cargo test --locked -p fs-core
cargo test --release --locked -p fs-core
cargo clippy --locked -p fs-core --all-targets
python3 tools/tests/context.py --exercise \
  docs/evidence/epoll-creation-rollback-20261229/workspace-debug-final.log.gz
```

## Results

- `before.log`: the unmodified implementation failed all four new regressions;
  fd exhaustion retained `[1,1,1,1,0]`, and inode/dentry failures returned
  `-ENFILE` instead of `-ENOMEM`.
- `focused-after-final.log.gz`: 4/4 passed, 0 failed, 0 ignored.
- `fs-core-debug-final.log.gz`: 191 passed, 0 failed, 0 ignored.
- `fs-core-release-final.log.gz`: 191 passed, 0 failed, 0 ignored.
- `workspace-debug-final.log.gz`: 2,065 passed; the workspace gate checked the
  staged Rust input identity and exited 0.
- Clippy completed without diagnostics.

`before-path-error.log` is an invocation-path error from the first scratch
attempt, not a test result; it is retained only to distinguish it from the
actual pre-fix run in `before.log`. `before-initial.log` and the non-`-final`
logs are earlier candidate artifacts; the `-final` files above are the tested
final source snapshot.

## Open gates

The regression covers fd, inode, dentry, and file exhaustion plus retry after
each failure. It does not prove singleton anonymous-inode behavior, file
private-data placement, `next_ino` rollback, watch-list semantics, a payload
syscall caller, or the broader `files`/`policy`/`dispatch` integration gates.
The full 149-test SLUB SMP Miri group remains unrun because safe memory
headroom is insufficient; no Miri result is claimed for this VFS unit.
