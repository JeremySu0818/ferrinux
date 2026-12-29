# SLUB allocation zeroing recovery — 2026-12-30

Base: `073fa662bc17c156ccb8abf9a73fcf8d93151289`

Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

Status: a partial, source-derived repair. The `large` and `pool` obligations
remain open; this is not a full-rewrite, Miri, payload, or runtime-C closure
claim.

## Predicted and reproduced mismatches

The pinned paths require three distinct operations:

- `slab_post_alloc_hook` clears the complete cache `object_size`, not merely
  the requested byte count (`mm/slub.c:4651-4700`).
- With KASAN disabled, `post_alloc_hook` clears the complete allocated order
  span for `__GFP_ZERO` (`mm/page_alloc.c:1841-1890`).
- A preserved `krealloc` clears its spare tail when initialization is
  requested (`mm/slub.c:7013-7020`).

The Rust implementation instead cleared only requested slab bytes, skipped
large allocations, suppressed slab-lookup errors, and returned preserved
`krealloc` objects without clearing their tails. The following inputs were
run before the repair and failed with the predicted observations:

1. A 64-byte request from a 128-byte cache, recycled with `0xA5` bytes:
   bytes 64–127 remained nonzero (`before-initial-zeroing.log.gz`).
2. A recycled order-2 large allocation: the old span remained nonzero
   (`before-initial-zeroing.log.gz`).
3. Preserved slab and large `krealloc` calls with `__GFP_ZERO`: the spare
   tails remained nonzero (`before-krealloc-zeroing.log.gz`).

## Implemented operations

- `slabmem::zero_bytes` validates slab membership, order extent, and complete
  page-window coverage before filling the range, preventing partial writes.
- `kmalloc_node` uses the tracked allocation result, clears the full slab
  object or large order span, and releases the private allocation through its
  tracked owner if zeroing fails. Cleanup failure is fail-loud because no
  caller-visible handle exists yet.
- `kmem_cache_zalloc` uses the same atomic full-object helper and cleanup
  discipline.
- Preserved `krealloc` clears `[new_size, ks)` for slab and large objects;
  `new_size == ks` remains a no-op. Growth retains the existing allocate,
  copy, and distinct-old-free sequence.

Short-window regressions cover both public allocation paths and the wrapper.
They check the original error, unchanged object bytes and accounting after
cleanup, and a successful retry after repairing the window.

## Verification

- Focused debug targets: **16 + 5 + 18 = 39 passed**, zero failed/ignored
  (`focused-debug.log.gz`).
- Complete SLUB native debug: **372 passed**, zero failed/ignored
  (`native-debug.log.gz`).
- Complete SLUB native release: **372 passed**, zero failed/ignored
  (`native-release.log.gz`).
- Official staged workspace gate: **2108 passed**, exit 0
  (`workspace.log.gz`). Its header records the base, pin, and all five staged
  Rust blob identities.
- `cargo clippy --locked -p slub --all-targets -- -D warnings`: clean
  (`clippy.log.gz`).
- `cargo fmt --check -p slub` and `git diff --check`: clean.

The first workspace attempt exhausted the disk quota while compiling
incremental artifacts and exited 101; its raw failure is retained as
`workspace-quota-failed.log.gz`. The successful retry used a fresh external
target, `CARGO_INCREMENTAL=0`, and
`CARGO_BUILD_JOBS=1`. No test failure or skipped case is hidden by that retry.

## Remaining boundaries

- No Miri run was performed for this candidate. The active pool and RCU jobs
  remain unACKed, and the full 149-test SLUB SMP Miri group still requires at
  least 13,312 MiB available.
- Large-object `krealloc` growth remains `KreallocLargeGrow`; old-object free
  and dual-error ownership, dynamic registry storage, pool release policy,
  live SMP/IRQ/hotplug, payload, and QEMU remain open.
- The low-level `slab_alloc_node` still records the zeroing decision while the
  production zalloc wrappers perform backing writes. Direct external callers
  supplying `__GFP_ZERO` outside those wrappers remain an audit item. The
  in-tree `desc_zalloc` caller is covered by the follow-up evidence in
  `docs/evidence/desc-zalloc-zeroing-20261230/`; the reviewed in-tree sheaf
  caller abstracts its bytes into zero-initialized pool slots.
