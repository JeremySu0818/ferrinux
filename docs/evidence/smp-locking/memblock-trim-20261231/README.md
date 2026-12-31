# Memblock partial-page trim and accounting milestone

Final candidate image: `53da317a4236723dbed1a45629c32eab5a7440afbd56cd9dda86ee621c84c792`.
Base Ferrinux revision: `d6b1aa65c6cf56374cc388ef11ff719baad74df6`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Bounded operation

`e820__memblock_setup` calls `memblock_trim_memory(PAGE_SIZE)` after ingesting
the E820 RAM entries (`arch/x86/kernel/e820.c:1376-1377`). The Rust
`ingest_e820_table` caller now performs the same operation through
`RegionList::trim_memory`.

`RegionList` also keeps `total_size` as incremental state instead of recomputing
it from the current regions. Insertion and removal update it at the pinned
points. A nonempty partial-page trim changes the region without changing the
field, while whole-region removal subtracts the region's current size. This
preserves the pinned observable distinction between `memblock.memory.total_size`
and the sum of its regions; reservation flags remain intact.

The distinguishing input is the low RAM tail `[0x1000, 0x9fc00)`. Before the
fix Rust retained size `0x9ec00`; the pinned trim produces size `0x9e000`.
A trim-only implementation that recomputed the total would incorrectly change
the NPROC estimate. The regression requires the region to become `0x9e000`
while `total_size` remains `0x7ff7dc00`. A second regression checks that a
later removal subtracts the trimmed region's current size.

## Verification

- The pre-fix regression failed at the expected region-size assertion
  (`650240` versus `647168`). The fixed focused test passes.
- Debug and release `cargo test --locked -p memblock` pass: 53 tests across the
  crate's integration targets, plus doc-tests. The randomized flagged-reservation
  test also checks `total_size == region sum` after every no-trim operation.
- Workspace job `5c74051ec273`: **2,532 passed**, zero failed, zero ignored,
  across 412 result groups. The original compressed log embeds the exact staged
  Rust diff and was checked against the index.
- Changed-file `rustfmt --check` and `git diff --check` pass. Clippy reports only
  pre-existing warnings in untouched memblock test files. The crate-wide fmt
  check retains pre-existing formatting differences in those untouched files.
- Build job `ee1e78f963c6` and `xtask verify` pass on the immutable image above;
  see `build-job.log`, `build-record.json`, and `verify.log`.
- Q35 matrix job `e63b8a7c2f2f`: **20/20 DIFF-PASS**. All eight boots reached
  the model on attempt 1, with no retries and no model panic sentinel. Complete
  comparisons, metadata, attempts, and raw logs are under `matrix/`.

## NPROC boundary and geometry evidence

Both sides of the bounded NPROC probe completed with the same initramfs and
Q35 inputs. `RC=0`, `BADRC=-22`, and `NULLRC=-14` match, but the initial values
remain different: reference `CUR=MAX=7881`, Rust `CUR=MAX=8029`. The earlier
Rust candidate reported 8030; the new image's larger kernel-image reservation
moves the snapshot estimate from `0x7d79b` to `0x7d779` pages. This is still a
**DIFF-FAIL**, not a parity claim. See `nproc-probe/differential.json` and the
raw logs in that directory.

The controlled post-fix GDB diagnostic (`geometry-rust/`) shows the intended
memory behavior directly: region 0 has size `0x9e000`, while
`MEM_TOTAL_FIELD=0x7ff7dc00` and the current region sum is `0x7ff7d000`, matching
the reference dump's distinction. The diagnostic jobs `4794ef88b1d2` and
`a28d9f792843` were intentional GDB kills with exit `4`; they are preserved as
diagnostics, not passing boots. The second job's raw GDB output is `gdb.log`.

Exact NPROC/reservation parity, the other early allocator producers, general
VFS/rootfs behavior, and the VT8237 RESUME_EARLY path remain open. No synthetic
reservation, hard-coded NPROC result, or weakened gate is used to close them.
