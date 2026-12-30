# Kobject sysfs link validation — 2026-12-31

Status: bounded parent/target and link-name handling is implemented and verified.
General sysfs/VFS, arbitrary-length kernfs name storage, and the other SMP gates
remain open.

## Counterexample and owner

Pinned `sysfs_do_create_link` resolves the parent first and returns `-EFAULT`
when a non-root parent has no sysfs directory, then returns `-ENOENT` when the
target has none. `KobjectTable::sysfs_create_link` previously accepted both
states and published link records. It also truncated long names and did not
apply C-string NUL semantics consistently during removal.

The repair validates parent then target while preserving the root `NIL` control,
uses one C-string view for create/remove, and reports the crate's recorded
`NAME_MAX` capacity error instead of silently truncating. Arbitrary-length
kernfs name storage remains a separate model gap; this is not a claim of general
sysfs or VFS parity.

## Verification state

- An isolated baseline export at HEAD `4c17017b…` with the new regression tests
  fails **19 passed / 2 failed**, exit 101. The raw log is `before/baseline.log`;
  the pre-change image is `before/rust-image.bin` (`8d2d772f…`).
- The fixed focused kobject tests pass **21/21** in debug and release. All
  driver-base tests pass, including the real CPU/node and memory/node link-pair
  callers. Touched-crate rustfmt and Clippy checks pass.
- Build job `0e344fff9d82` exited 0 and produced image `00220dc5…`; `xtask verify`
  and a standard Q35 boot both reached completion. Workspace job `2d7d127d3d5c`
  passed **2,367 tests** across 392 result groups with zero failures or ignored
  cases and `Exit 0`; its header matches both changed Rust inputs.
  `RUN-workspace.log.gz` and `workspace-inputs.txt` preserve the result. Matrix
  job `4546b4077d19` passed **20/20 DIFF-PASS** with one attempt per boot on
  image `00220dc5…`; all eight raw boot logs reached completion without a model
  panic.

## Reproduction

The baseline can be reconstructed by exporting `HEAD:rust/lib/kobject/src/lib.rs`
over an isolated copy of `rust/lib/kobject`, then running:

```sh
cargo test --manifest-path /tmp/opencode/kobject-link-baseline-20261231/Cargo.toml \
  --test kobject_tests
```
