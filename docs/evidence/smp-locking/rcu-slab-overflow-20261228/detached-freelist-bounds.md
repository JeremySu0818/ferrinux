# Detached-freelist input bounds — 2026-12-28

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Counterexamples

Pinned `__kmem_cache_free_bulk` returns before calling
`build_detached_freelist` for zero size (`mm/slub.c:7312-7321`), and its
callers provide an array containing the requested entries. The public Rust
helper accepted independent `size` and slice arguments but subtracted one and
indexed before validating them.

Two distinguishing inputs reproduce the defects in scratch:

- `size = 0`, empty output slice: the old code panics with subtraction overflow
  at `rust/mm/slub/src/sheaf.rs:1501`.
- `size = 2`, one-element output slice: the old code panics with an index-out-
  of-bounds access at `:1502`.

The reproducer is `detached-zero-short-repro.patch`; the raw failures are
`detached-zero-before.log.gz` and `detached-short-before.log.gz` (both exit
101).

## Caller review

The valid production paths do not enter either rejected case:
`kmem_cache_free_bulk` returns immediately for an empty slice and its loop
starts with `size = p.len()`, with later sizes only decreasing; the internal
`__kmem_cache_free_bulk` loop likewise calls the helper only for nonzero
remaining sizes. Thus the new preflight protects direct safe-API callers
without changing the pinned nonzero memory path.

## Implementation and regression

`build_detached_freelist` now returns `FreelistEmpty` for zero and
`OutputBufferTooSmall(p.len(), requested)` when `size > p.len()`, before the
first tail access or any `DetachedFreelist` mutation. The existing error enum
layout is unchanged. Since its requested-count payload is `u32`, inputs above
`u32::MAX` saturate only that diagnostic value; the bounds decision remains
fail-loud and no access occurs. Exact size_t diagnostics would require a
separate reviewed error representation.

The live regressions `detached_freelist_rejects_zero_size` and
`detached_freelist_rejects_short_output` pass 2/2 in debug and release and
check unchanged detached state and output bytes. The fixed logs are
`detached-after.log.gz` and `detached-after-release.log.gz`. Formatting passes.
Fresh debug workspace job `1430f3194546` passed 1,898 tests with zero failed
or ignored and an exact staged-input match. The promoted `free_tests` target
passes 23/23 in debug and release, including the bulk partial-failure cleanup
regression. Earlier native and Miri receipts are historical. Full native
crate, release workspace, full current SLUB Miri plus `free_tests`, payload,
and QEMU receipts for this Rust snapshot remain pending.
