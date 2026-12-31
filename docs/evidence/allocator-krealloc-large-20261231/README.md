# Large-allocation `krealloc` growth — 2026-12-31

Base: `f9d8030cbe515ce3175dfb8460f5982886dc85f8`

Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

Status: bounded Rust model repair; not a pinned-Linux differential, a live
runtime integration, or closure of the `large` dependency row.

## Source contract and mismatch

The pin's `__do_krealloc` allocates a replacement and copies
`min(new_size, orig_size ?: ks)` bytes (`mm/slub.c:7034-7041`). For a large
old object `orig_size` is zero and `ks = page_size(page)`; the outer wrapper
frees the old object only for a non-null, distinct replacement
(`mm/slub.c:7046-7058`).

Before this change, Rust returned `SlabError::KreallocLargeGrow` before
allocating, and its old-object release used only the slab lookup. The repair
uses checked `PageData` reads/writes for large endpoints, retains slab extent
checks for slab endpoints, and resolves both old and replacement ownership
through `free_replacement`.

## Discriminating cases

1. **Large to large success.** A 9,000-byte request has an order-2/16,384-byte
   old span; growth to 70,000 bytes needs an order-5/131,072-byte replacement.
   The fixture supplies an order-5 block at PFN 2112 and stamps every old-span
   byte with a repeating pattern. The old implementation returned
   `KreallocLargeGrow(8388608)` (`before-large-grow.log.gz`). The repaired code
   returns a distinct replacement, copies all 16,384 bytes, removes the old
   large range, installs the new range, and reverses the corresponding charge.
2. **Large-source copy failure.** The same growth is attempted with an empty
   `PageData` window. Large allocation itself needs no byte window; the source
   read does. The old implementation returned the guard error instead of
   reaching the copy (`before-large-source.log.gz`). The repaired code returns
   `BackingOutOfRange`, releases the replacement, and preserves the old bytes,
   large-range table, and vmstat charge.
3. **Slab to large neighbor control.** A 64-byte request from the 128-byte
   bucket grows to a 9,000-byte large allocation. The test checks all 128
   copied bytes and observes the old object in the per-CPU main sheaf. This is
   the pinned `free_to_pcs` fast-path commit point; it does not incorrectly
   require an immediate slab `inuse` decrement.

## Verification

Commands were run from `rust/` unless noted:

- `CARGO_BUILD_JOBS=24 cargo test --locked -p slub --test kmalloc_api_tests`:
  **18 passed**, exit 0 (`focused.log.gz`).
- `CARGO_BUILD_JOBS=24 cargo test --locked -p slub`: **406 passed**, exit 0
  (`native-debug.log.gz`).
- `CARGO_BUILD_JOBS=24 cargo test --locked --release -p slub`: **406 passed**,
  exit 0 (`native-release.log.gz`).
- `cargo fmt --check -p slub` and
  `CARGO_BUILD_JOBS=24 cargo clippy --locked -p slub --all-targets`: exit 0.
- From the repository root, the staged workspace gate
  `python3 tools/tests/context.py --exercise
  docs/evidence/allocator-krealloc-large-20261231/RUN.log.gz` ran
  `cd rust && cargo test --workspace --locked`: **2,408 passed**, exit 0,
  with no failing test result. The log header records the base, pin, and exact
  staged Rust blob identities. SHA-256:
  `3f42e9ffb565961561e68ef370ea472efc2a2d502c76ca43b78c526c63fa3fd8`.
- `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone
  krealloc-large-20261231 --record build-record-krealloc-large-20261231.json`
  produced image `47ad7b049587e04c41b43228322985d306fe253b51392edf8067c1195489d4f0`;
  `cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin` passed.
  The build record is `dist/build-record-krealloc-large-20261231.json`.
- Pinned-QEMU matrix job `8788f0e35945` passed with exit 0: **20/20 checks**,
  eight final logs, all on attempt 1, and `MATRIX-VALIDATE-PASS` for the same
  image. Raw evidence: `matrix-job.log`, `matrix-attempts.txt`,
  `matrix-logs.tar.gz` (SHA-256
  `01b485b76242dc43078fc98d6bc89b6f17706f64db680afa0e0f4547e814bbb2`),
  `matrix-validation.txt`, and `matrix-inputs.txt`.

The two failing before-logs are retained unchanged as evidence of the missing
paths. The `-pre-*` logs are retained passing attempts from immediately
preceding snapshots; the final logs above use the final Rust snapshot. No Miri
run was performed. No live Linux/Rust differential was produced for this unit.

## Remaining gates

- A failure of the old-object free after a successful copy still needs an
  explicit two-object ownership and retry design; this change does not roll
  back or claim atomicity for that transition.
- If replacement cleanup itself fails after a model copy error, the original
  error and the replacement's retry identity still need a dual-error contract.
- No production `krealloc` caller was found in the Rust tree; the tests are
  direct API regressions. A real caller and runtime differential are required
  before making a functional or runtime integration claim.
- The other allocator, dynamic-registry, RCU/IRQ/online, and SMP gates remain
  open. This unit does not close the general `large` row or any socket/sysfs,
  CRNG, or SMP parity claim.
