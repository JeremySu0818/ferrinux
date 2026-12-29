# Main integration and review

Applied the Rust and documentation delta from disposable root `3371f0af`
through `16d7854e` including the pending index, against `d0493136`. The
export was initialized independently. Its original Rust sources matched
main except for a generated build metadata file. All seven disposable
build records match the copies already in the imported evidence. Use
PROGRESS.md here for resumption. Older statements of open verification
requirements in logs and historical notes do not apply.

The review of the local range since origin/main covered allocator failure
ownership, AP startup, RCU slot borrowing and callback migration, and VFS
descriptor publication. This is a targeted review of the combined result.
The serialized models do not establish live SMP or full callback safety.
The registry is bounded and later map-changing buddy merges remain open.

The pipe dentry regression returned -23 on main before application and
-12 after integration. Linux fs/anon_inodes.c:164-165 also strips close-on-exec
before file allocation. Four native tests failed before the shared mask fix.
The corrected epoll and eventfd expectations follow that inner helper.
Timerfd and inotify now check both descriptor and file flags. Signalfd and
pipe serve as controls. All 33 focused tests pass.

Run with CARGO_BUILD_JOBS=24. The first two release snapshots omitted the
VFS include and allocator scenario files respectively. The first tool run
caught a stale discovery assertion. The final snapshot includes external
fixtures in its digest. Release passed 874 tests with no skips across buddy,
slub, fs-core, rcu, task and xarray. The final staged workspace passed 2141.
Tooling passed 36 tests. Clippy passed for all six crates. Rustfmt passed
for changed files. The package-wide check reports ten unchanged files.

The final xtask build and verify used main-final-20261230. Its SHA-256
matches dist/build-record-main-final-20261230.json. All 20 comparisons
passed across eight first-attempt boots. Four regular metadata checks were
skipped. The raw attempts and comparison receipts are in the matrix directory.
