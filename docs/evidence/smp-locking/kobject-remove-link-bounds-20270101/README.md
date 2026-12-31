# kobject `sysfs_remove_link` Active-Slice Bounds Fix (`kobject-remove-link-bounds-20270101`)

## Upstream Contract (Pinned Linux `v7.3.9` @ `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`)

- `fs/sysfs/symlink.c:146-156` (`sysfs_remove_link`) and
  `fs/kernfs/dir.c:1784-1809` (`kernfs_remove_by_name_ns`):
  - Removing a non-existent symlink (including an empty name under the sysfs
    root `kobj == NULL`) is a safe no-op and never modifies unrelated entries
    or crashes the kernel.

## Defect Fixed

`KobjectTable::sysfs_remove_link` (`rust/lib/kobject/src/lib.rs:1040-1060`)
scanned the entire backing array `self.links.iter().position(...)` instead of
the active prefix `self.links[..self.nlinks].iter().position(...)`.

Because unused tail entries (`self.links[self.nlinks..]`) are zero-initialized
with `LinkRec::ZERO` (`from == NIL`, `name_len == 0`, `name_id == 0`), calling
`sysfs_remove_link(NIL, b"")` or `sysfs_remove_link(NIL, b"\0...")` matched the
first unused slot `i == self.nlinks` and then panicked inside
`self.links[..self.nlinks].copy_within(i + 1..self.nlinks, i)` with
`range start index 1 out of range for slice of length 0` (or `nlinks + 1 > nlinks`).

Restricting the search to `self.links[..self.nlinks]` aligns removal with
`links_of` and makes missing empty-name root removals a safe no-op.

## Verification Evidence

- Base HEAD: `a5291bcf942ac10c442eda88bfff6e2a021f1d43`
- Red reproduction (`red.log` inside `build-and-unit-logs.tar.gz`):
  `sysfs_remove_link_ignores_unused_zero_slots` panicked before the fix with
  `range start index 1 out of range for slice of length 0`.
- Green crate checks (`clippy.log`, `test-debug.log`, `test-release.log` inside
  `build-and-unit-logs.tar.gz`):
  - `rustfmt --check rust/lib/kobject/src/lib.rs rust/lib/kobject/tests/kobject_tests.rs`
  - `cargo clippy --manifest-path rust/Cargo.toml --locked -p kobject --tests -- -D warnings`
  - `cargo test --manifest-path rust/Cargo.toml --locked -p kobject -p drivers-base`:
    24/24 `kobject` + 71/71 `drivers-base` passed (debug & release).
- Build & image verification (`build-58d25a965e26.json.gz`,
  `dist/build-record-kobject-remove-link-bounds-20270101.json`, `build.log` in tarball):
  - Candidate image SHA-256: `17b54a637941a953b9282021d1cfb6a71c15958307d6358f6bdeb6f38b45845b`
- Workspace exercise (`workspace-44908f13943b.json.gz`, `workspace.log.gz`,
  `exercise.log` in tarball): 2,614 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`matrix-7a2438ae30b3.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries).

## Remaining Gaps

- General kernfs/sysfs VFS backing, `sysfs_remove_link` missing-parent WARN,
  tagged-namespace links, and kobject/kernfs lifetime decoupling remain open.
