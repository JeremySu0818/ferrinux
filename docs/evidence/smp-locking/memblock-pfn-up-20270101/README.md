# Memblock `pfn_up` Unsigned Wrapping Semantics Fix (`memblock-pfn-up-20270101`)

## Upstream Contract (Pinned Linux `v7.3.9` @ `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`)

- `include/linux/pfn.h:10`:
  `#define PFN_UP(x) (((x) + PAGE_SIZE - 1) >> PAGE_SHIFT)`
- `mm/memblock.c:1458-1469` (`__next_mem_pfn_range`):
  Computes `PFN_UP(r->base)` and `PFN_DOWN(r->base + r->size)` in C unsigned
  (`phys_addr_t` / `u64`) modular arithmetic.

## Defect Fixed

- `rust/mm/memblock/src/region.rs:110-112` implemented `pfn_up(x: u64)` using
  checked-in-debug `+` (`(x + PAGE_SIZE - 1) >> PAGE_SHIFT`).
- For inputs in `[u64::MAX - PAGE_SIZE + 2, u64::MAX]` (`0xffff_ffff_ffff_f001..=u64::MAX`),
  `pfn_up` panicked in debug builds (`attempt to add with overflow`) and wrapped
  only in release builds, creating a profile-sensitive divergence from pinned
  Linux modular `PFN_UP(x)` arithmetic.
- Changed `pfn_up(x: u64)` to `x.wrapping_add(PAGE_SIZE - 1) >> PAGE_SHIFT` so
  debug and release builds produce identical modular results (`pfn_up(u64::MAX - 4094) == 0`,
  `pfn_up(u64::MAX) == 0`, while `pfn_up(u64::MAX - 4095) == (u64::MAX >> PAGE_SHIFT)`).

## Verification Evidence

- Base HEAD: `e5d909cd9c8d450a9308965831316c8968f2a2c1`
- Red reproduction (`red.log` in `build-and-unit-logs.tar.gz`):
  `pfn_helpers` panicked before the fix at `mm/memblock/src/region.rs:111:6: attempt to add with overflow`.
- Green crate checks (`clippy.log`, `test-debug.log`, `test-release.log` in tarball):
  - `rustfmt --check rust/mm/memblock/src/region.rs`
  - `cargo clippy --manifest-path rust/Cargo.toml --locked -p memblock --lib --test memblock_tests -- -D warnings`
  - `cargo test --manifest-path rust/Cargo.toml --locked -p memblock`: 59/59 passed (debug & release).
- Build & image verification (`build-b71abcc53cce.json.gz`,
  `dist/build-record-memblock-pfn-up-20270101.json`, `build.log` in tarball):
  - Candidate image SHA-256: `4c1de80fba2da955f3c06a0482893070079144bc758699ae68875274d94586c5`
- Workspace exercise (`workspace-842f76659645.json.gz`, `workspace.log.gz`,
  `exercise.log` in tarball): 2,615 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`matrix-9351348119d8.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries).

## Remaining Gaps

- Post-buddy slab region-array growth, cross-image NPROC reservation geometry,
  and NUMA multi-node region assignment remain open.
