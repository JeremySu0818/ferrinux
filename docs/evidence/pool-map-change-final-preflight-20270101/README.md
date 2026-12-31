# Terminal map-change final-list preflight — 2027-01-01

Status: bounded allocator repair with host consumer regressions. The `pool`,
`files`, `vmas`, `large`, and `smp` rows remain **recheck**. This is not a
completed Linux differential, a production teardown caller, or full-rewrite
closure. Base `6956392e1c2ae578d11d3ded2c9a61c60a78f847`; pinned Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Counterexample and prediction

The pinned `__free_one_page_core` can delete an order-9 buddy, change its
pageblock migratetype, and then insert the combined order-10 block
(`mm/page_alloc.c:953-1041`). The Rust `free_slab` path clears the SLUB record
and unaccounts before entering that buddy free (`mm/slub.c:3522-3536`).
Previously `preflight_buddy_merges` stopped after validating a terminal
cross-migratetype deletion and returned no final-insertion plan. A corrupt
final `free_area[10].free_list[UNMOVABLE].next` therefore reached the real
`list_add` only after the SLUB record, vmstat, PCP/page metadata, and earlier
buddy mutations.

The discriminating fixture allocates an order-9 pool slab at PFN 512
(`UNMOVABLE`), with its order-9 buddy at PFN 0 (`MOVABLE`), and poisons the
final order-10 `UNMOVABLE` head's `next` link. The valid-head control and the
repaired retry must release the same slab. Before the fix, the corrupt run
returned `CorruptList` but changed vmstat from `(reclaimable=0,
unreclaimable=2097152)` to `(0, 0)`, proving loss of the slab charge; see
`regression-before.log`.

## Repair

`rust/mm/page_alloc/src/objfree.rs` now carries a terminal pageblock-change
plan through the read-only merge preflight. Final insertion validation uses
the planned post-write migratetype, including the shared mobility-disabled
`UNMOVABLE` force used by the real `change_pageblock_range`. The new final-list
check is limited to a single chunk; nonterminal map changes, multi-chunk
state recovery, and intrusive-list simulation remain open. The pinned operation
order and public interfaces are unchanged.

## Consumer regressions

- `rust/mm/slub/tests/pool_tests.rs`: rejection preserves the pool base,
  freelist head, in-use count, vmstat, slab record, original order-9 buddy,
  pageblock type, free-list membership, and zone counters. Repairing only the
  final link retries successfully and produces the order-10 buddy.
- `rust/fs/core/tests/slab_file_table_tests.rs`: a clean order-9 release clears
  all file handles; the poisoned run returns `CorruptList` with every handle
  and the in-use count preserved.
- `rust/mm/mmap/tests/slab_mm_tests.rs`: the equivalent clean VMA release
  clears all slots; the poisoned run returns `CorruptList` with every VMA slot
  preserved.

The parts consumers own their model borrow, so their clean and poisoned cases
use independent fixtures. The pool regression covers repair and retry of the
same owned slab.

## Verification

Focused post-fix commands, each with one passing test in both profiles, are in
`pool-debug.log`, `pool-release.log`, `file-table-debug.log`,
`file-table-release.log`, `slab-mm-debug.log`, and `slab-mm-release.log`.
The complete affected targets also passed in both profiles:

- `cargo test --locked -p buddy` and `cargo test --locked --release -p buddy`:
  164 tests per profile.
- `cargo test --locked -p slub` and `cargo test --locked --release -p slub`:
  all SLUB integration targets passed.
- `cargo test --locked -p fs-core --test slab_file_table_tests` and the release
  form: 9/9 per profile.
- `cargo test --locked -p mmap --test slab_mm_tests` and the release form:
  23/23 per profile.
- `cargo fmt --check -p buddy -p slub -p fs-core -p mmap` and the Rust and
  documentation diff checks passed.
- The final staged debug workspace `workspace-verified.log.gz` passed **2,632
  tests**.

The final release workspace job `084c0996b4c2` passed **2,632 tests** with exit
0, `matches_index=true`, and exact snapshot `32c6bbd0e4191de79b899fd54374ecded3ba53e7209c3928e45cf11abce8cfc4`;
see `workspace-verified-release.log`. Intermediate jobs `14ce7f54c6c2` and
`1f5b9118cbad` each passed 2,631 tests but were superseded by subsequent snapshot
changes; see `job-review.txt` and the retained raw logs.

Payload build job `ae95e774a575` exited 0. `xtask verify` passed on image
`665ae8c1daab636aae6c7fec9362642541695f07d1db84284365f6b72a82f44e`; see
`payload-build.log`, `payload-verify.log`, and
`dist/build-record-pool-map-change-final-20270101.json`. Q35 job `7896e1ed5a5c`
passed **20/20 DIFF-PASS** checks on that immutable image, with all eight boots
on attempt 1; see `q35-summary.txt`, `q35-matrix.log`, and `q35-logs.tar.gz`.
No live-SMP, pinned-C differential, or full-rewrite closure is claimed.

## Remaining gates

Nonterminal and multi-chunk map-changing recovery, reviewed usemap fault
injection, later intrusive buddy-list recovery, a real production teardown
caller, consumer-side repaired retry where the model borrow prevents direct
repair, pinned differential execution, and real SMP/hotplug verification stay
open. The full Ferrinux rewrite remains incomplete.
