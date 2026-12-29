# Custom freepointer-offset creation validation — 2026-12-30

## Contract and counterexample

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`,
`mm/slab_common.c:create_cache` (`:240-246`), rejects a custom freepointer
offset with `-EINVAL` before `kmem_cache_zalloc` when any of these is true:

- `freeptr_offset >= object_size`;
- neither `SLAB_TYPESAFE_BY_RCU` nor `args->ctor` is present; or
- the offset is not aligned to `freeptr_t`.

The Rust mirror previously checked only the bound and alignment. With
`object_size = 64`, `use_freeptr_offset = true`, `freeptr_offset = 32`, no
constructor, and flags `0`, Linux predicts `-EINVAL` with no descriptor
allocation. The old Rust path could proceed to `desc_zalloc`; the fixed path
returns `SlabError::InvalidFreeptrOffset` and leaves the registry unchanged.
The check remains inside `create_cache`, after the alias attempt, matching the
pinned order. A merge hit therefore returns the existing cache and increments
its refcount without reaching this later check. `SLAB_PANIC` retains the
panic path; the non-PANIC path returns the model error.

The regression in `rust/mm/slub/tests/init_chain_tests.rs` covers the
 distinguishing case, out-of-range and unaligned offsets, valid RCU and constructor
controls, and the alias-ordering control. The valid controls deliberately
reach the `CACHE_NONE` descriptor-allocation guard so the test can distinguish
acceptance by the sanity check without requiring a second allocator fixture.

## Verification

All commands ran in `/tmp/opencode/registry-rollback-probe` against the staged
Rust inputs; the reference pin was verified at the same commit above.

- Focused public-entry regression: **1 passed**.
- `init_chain_tests` + `create_tests`: **22 + 9 = 31 passed** in debug and
  release, with no ignored tests (`debug.log.gz`, `release.log.gz`).
- Official staged workspace exercise: **2112 passed, 0 failed, 0 ignored**
  (`exercise-final.log.gz`). An earlier manual workspace attempt failed only
  because `/tmp` ran out of disk; its log is `workspace-failed.log.gz`.
- `cargo clippy --locked -p slub --all-targets`: clean (`clippy.log.gz`).
- `cargo fmt -p slub -- --check`: clean (`fmt.log.gz`).

The payload build and `xtask verify` passed. The tested image SHA-256 is
`ee100825c273e1792e9f02e1dfc083c857979dd819702c8f2fa43d522fee5596`;
see `payload-build.log.gz`, `payload-verify.log.gz`, and `build-record.json`.
The pinned QEMU matrix passed **20/20**: all eight boots reached the model and
all 20 comparison files passed. Raw logs, attempts, and comparison receipts are
under `matrix/`; `qemu.log.gz` summarizes the run. Raw matrix logs are stored
as byte-preserving `.log.gz` files so their CRLF serial output remains intact.

Two earlier matrix attempts are retained to document environment failures, not
kernel failures: `matrix-failed-missing-initramfs/` lacked the reference
initramfs because `FERRINUX_REF_ROOT` was unset, and
`matrix-failed-missing-golden/` lacked the scratch checkout's golden directory.
The successful run used the pinned reference root and a temporary link to the
main checkout's tracked golden captures; the link was removed afterward.

## Remaining gates

This is a bounded creation-validation repair. It does not replace `CACHE_CAP`,
implement arbitrary cache destruction or ID reuse, establish a production
allocator for dynamic registry growth, close pool release/stale-handle policy,
or prove live SMP/IRQ/hotplug behavior. No fresh Miri run is claimed; the full
149-test SLUB SMP Miri group remains unlaunched because available memory is
below its 13,312 MiB admission threshold. The registry dependency row remains
`recheck`.

Repository-tooling note: `check_docs.py --write` could not complete in this
scratch export. Its startup files exceed the 12 KiB bound, and the export lacks
`maps/upstream-map.toml` and the root `README.md`; no generated index update or
documentation-check pass is claimed.
