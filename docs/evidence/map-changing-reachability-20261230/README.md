# Map-changing merge reachability audit — 2026-12-30

Scratch audit only; no production source change is claimed.
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Finding

An attempted order-9 cross-migratetype failure injection did not reach the
intended `change_pageblock_range` error. Clearing a section's usemap pointer
makes `get_pageblock_migratetype` return zero for every PFN in that section.
Consequently, the target and buddy both read `MIGRATE_UNMOVABLE`; the
cross-migratetype merge branch is not entered. The raw probe records `Ok(())`
for the free, not the expected `PfnOutOfRange`.

The probe also confirmed that the large-kmalloc dispatch itself was reached
(`virt_to_slab` returned `SlabNotFound`, and the large range was released).
Thus the failed experiment is a fixture/reachability limitation, not evidence
of a production success or a new allocator defect.

## Disposition

The experimental `rust/mm/slub/tests/large_tests.rs` edits were reverted. No
invalid memory access is needed or permitted to manufacture this branch. The
map-changing recovery obligation remains open; a future test must preserve the
initial migratetype reads while independently forcing the later usemap write
to fail, or use a different production-backed counterexample.

Raw probe: `probe.log.gz` (captured from
`/tmp/opencode/map-changing-preflight-probe4.log`). The main checkout and the
running Miri jobs were not modified.
