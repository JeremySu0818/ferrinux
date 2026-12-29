# Cache-creation flag validation — 2026-12-30

## Contract and counterexample

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`,
`mm/slab_common.c:__kmem_cache_create_args` (`:357-360` and `:396-405`),
rejects flags outside `SLAB_FLAGS_PERMITTED` with `-EINVAL` before the alias
walk. The outer error path panics only when `SLAB_PANIC` is present; otherwise
it reports the failure and returns `NULL`.

The Rust mirror previously panicked for every invalid flag set. With
`flags = 1 << 31`, no `SLAB_PANIC`, and an existing mergeable cache, Linux
predicts `InvalidSlabFlags` (the model's `-EINVAL` result), no alias, and an
unchanged refcount. The fixed path returns that error before
`__kmem_cache_alias`; `SLAB_PANIC` retains the panic branch. A permitted flags
control follows the normal path to the existing descriptor-allocation guard.

The regression is in `rust/mm/slub/tests/init_chain_tests.rs` and exercises the
public `kmem_cache_create` entry, not a test-only helper.

## Verification

- Focused high-bit/alias-ordering regression: **1 passed**.
- `init_chain_tests` + `create_tests`: **23 + 9 = 32 passed** in debug and
  release, with no ignored tests (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise: **2113 passed, 0 failed, 0 ignored**
  (`exercise.log.gz`).
- `cargo clippy --locked -p slub --all-targets` and
  `cargo fmt -p slub -- --check`: clean (`clippy.log.gz`, `fmt.log.gz`).
- Payload build and `xtask verify`: passed. Image SHA-256:
  `87212bba7f6b23644ed872a16c813bce65cdb6926253295276966630e64cf651`
  (`payload-build.log.gz`, `payload-verify.log.gz`, `build-record.json`).
- Pinned QEMU matrix: **20/20 passed**, with all eight boots reaching the model
  and all 20 comparison verdicts `DIFF-PASS` (`matrix/`, `qemu.log.gz`). Raw
  serial logs are byte-preserving `.log.gz` files.

## Remaining gates

This repairs only the outer flag-validation branch. Dynamic registry storage,
arbitrary cache destruction/ID reuse, pool release/stale handles, the full
149-test SLUB SMP Miri group, and live SMP/IRQ/hotplug remain open. No fresh
Miri result is claimed. The scratch `check_docs.py` limitation is recorded in
`docs/evidence/freeptr-offset-20261230/README.md`; no documentation-index pass
is claimed here either.
