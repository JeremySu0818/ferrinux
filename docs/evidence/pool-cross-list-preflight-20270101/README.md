# Cross-list buddy-link preflight — 2027-01-01

Status: bounded allocator repair with a pool consumer regression. The `pool`,
`files`, `vmas`, `large`, and `smp` rows remain **recheck**. This is not a
completed Linux differential, production teardown caller, or full-rewrite
closure. Base `233ae9cb09adb4c7f5e83ecf6d1f25b9c1055068`; pinned Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Counterexample and prediction

The pinned intrusive list operations require a page's links to belong to the
list named by the operation (`mm/page_alloc.c:857-878`, `list_del`). The Rust
preflight previously resolved each link to any arena page, without checking
that the neighbor was a buddy head of the same zone, order, and migratetype.
It also did not simulate the link changes made by an earlier deletion.

The regression allocates a pool slab at PFN 0, with an order-0 free buddy at
PFN 1 and an order-1 free buddy at PFN 2. It sets page 1's `next` to page 2's
list key and page 2's `prev` to page 1's list key. Both links resolve in
isolation, so the old preflight passes. The first real deletion changes page
2's `prev` to the order-0 list head; the second deletion then returns
`CorruptList` after the SLUB record, vmstat, PCP, and earlier buddy mutations.
Before the fix, vmstat changed from `(0, 4096)` to `(0, 0)`; see
`regression-before.log`.

This is deliberately corrupt metadata and a model fail-loud regression, not a
claim that pinned C returns `NotOnList` for the same input. The pinned list
hardening checks are local, while the model's named-head resolver is stricter.
The repair preserves valid-list operation order and protects model ownership;
the remaining model gap is tracked rather than presented as a Linux
differential.

## Repair

`rust/mm/page_alloc/src/objfree.rs` adds a read-only list-slot resolver for
preflight deletion and final insertion. A page neighbor must be a buddy head
in the same zone, order, and migratetype as the operation; otherwise it returns
`NotOnList` or `MigratetypeMismatch` before the SLUB or buddy mutation. The real
list operations and their ordering are unchanged. Dynamic recovery after
multiple intrusive mutations remains a separate obligation.

The regression checks preserved pool base, freelist head, in-use count, vmstat,
slab record, both buddy heads/orders, and zone counters. Restoring only the two
cross-list links retries the same slab successfully and produces the order-2
buddy.

## Verification

- `regression-before.log`: the pre-fix vmstat loss described above.
- `pool-debug.log` and `pool-release.log`: the fixed regression and repaired
  retry pass in both profiles.
- Complete pool, buddy, SLUB, file-table, and VMA targets pass in debug and
  release.
- The staged debug workspace `workspace-debug.log.gz` passed **2,633 tests**.
- The matching release workspace job `cf4625d8a17d` passed **2,633 tests** with
  exit 0, `matches_index=true`, and exact snapshot
  `de084ef17225046d0f91a29b290743b1d7a2a35871acf442e1fd1810e6100c16`; see
  `workspace-release.log`.
- Formatting and Clippy for `buddy`, `slub`, `fs-core`, and `mmap` pass.
- Payload Clippy remains unavailable because of the existing `no_std` unwind
  error. The exploratory parent export lacked generated `build_info_gen.rs`;
  `payload-clippy-baseline.log` is retained as an inconclusive probe, not a
  baseline comparison or a gate.

Payload build job `e4c05294ec10` exited 0, and `xtask verify` passed on image
`80e4ff7a914fdd2c73e737e74c866f27b9ee4be4c8207dd31854f9b289efe5be`; see
`payload-build.log`, `payload-verify.log`, and
`dist/build-record-pool-cross-list-final-20270101.json`. Q35 job `cdde88bb0687` passed **20/20 DIFF-PASS** checks on that immutable
image, with all eight boots on attempt 1; see `q35-summary.txt`,
`q35-matrix.log`, and `q35-logs.tar.gz`. No live-SMP or pinned-C differential
result is claimed. Nonterminal/multi-chunk
map changes, dynamic intrusive-list recovery, reviewed usemap fault injection,
a real production teardown caller, consumer-side repaired retry, and real
SMP/hotplug verification remain open.
