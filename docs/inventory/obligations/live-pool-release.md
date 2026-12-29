# Pool release ownership and failure contract

Status: partially addressed in the combined recovery candidate on `35b9db26`; `pool` remains
recheck. This is not a claimed Linux differential or a completed repair. The
unmodified pool and file-table baselines pass 2/2 and 6/6; see
`docs/evidence/allocator-recovery-20261228/pool-tests.log.gz` and
`docs/evidence/allocator-recovery-20261228/pool-slab-file-table-tests.log.gz`.

## Observed Rust paths

- `BackedObjectPool::alloc` and `free` update the pool's local `free_head` and
  `inuse`, while the authoritative slab record is accessed through
  `BuddyObjModel`. The intended relationship between those two representations
  must be checked through a real pool consumer.
- `BackedObjectPool::free_pool` and `PoolParts::free_pool` call `free_slab`
  directly, even when `inuse` is nonzero. Pinned `__slab_free` reaches
  `discard_slab` only after `new.inuse == 0` (`mm/slub.c:5874-5904`); there is
  no upstream `free_pool` entry that defines outstanding-object semantics.
- `SlabFileTableParts::free_table` and `SlabMmStructParts::free_mm` consume
  `self`, call the pool release, and return their slot arrays unchanged on
  success. Their `slots` fields are public, so stale handle/VMA identities are
  observable after the slab has been returned. On a buddy-return error, the
  consumed parts are dropped instead of being returned for retry.

## Required resolution

Determine from the pool's real consumers whether release requires an empty pool,
flushes outstanding objects, or rejects them. Preserve the existing public API
unless a contract change is explicitly justified. A correct repair must cover:

1. Allocation and free update the intended authoritative record and local
   working set without divergence, including reuse after a failed operation.
2. Release with zero and nonzero `inuse`, with the selected policy and exact
   error/ownership behavior derived from the consumer contract.
3. Successful release clears or invalidates every handle/VMA slot exactly once;
   a failed release preserves the parts and all slots for repair and retry.
   The current `Result<Self>` signature cannot satisfy both outcomes: an error
   drops `self`. A failure-atomic API or an explicitly documented consume-on-error
   contract is required; a slot-only patch would leave that gap open. A possible
   compatibility migration is to add failure-atomic `&mut self` methods for the
   two consumers and move them off the consuming wrappers, while retaining any
   old wrapper only with explicit stale-slot clearing and consume-on-error
   documentation.
4. `SlabFileTable` and `SlabMmStruct` consumers observe no stale handle after
   release, and repeated teardown does not double-free.
5. Buddy zone/order/alignment/range/PCP failures leave the pool, slots, vmstat,
   and buddy ownership unchanged before any record or accounting mutation.

Do not silently choose rejection, flushing, or slot clearing without recording
the selected contract and its consumer evidence. This finding remains open
until those cases have a production caller and differential or failure-injection
proof.

## Scratch repair and remaining boundaries

The pool now also validates local/record `inuse` agreement, commits both
representations on allocation/free, and restores them on failed writes. The
regression and mismatch evidence is in `../../evidence/pool-inuse-20261229/`.
This addresses item 1 only; the release-policy, failure-injection, multi-slab,
cache-flag, and stale-handle gaps below remain open.

The existing pool and file-table tests release slabs with nonzero `inuse`, so
the candidate preserves that whole-owned-slab teardown policy rather than
introducing an upstream-unsupported rejection or per-object flush. Returning
the slab releases the page; the pool counters are reset only after success.
`PoolParts::free_pool_mut` provides a non-consuming operation, and
`SlabFileTableParts::free_table_mut` / `SlabMmStructParts::free_mm_mut` clear
their slots only after that operation succeeds. The old consuming wrappers
remain as documented consume-on-error compatibility APIs.

`BackedObjectPool::alloc_write` also makes record initialization failure
atomic for the file-table and ordinary VMA allocation paths: the normal pop
happens first, and a failed all-or-nothing backing write restores `free_head`
and `inuse`. Its stride bound and rollback are covered by
`alloc_write_failure_restores_freelist`; `pool_release_failure_preserves_parts_for_retry`
covers zone-preflight failure, retry, and repeated-release protection. Base
stale-handle traces are under
`docs/evidence/allocator-recovery-20261228/recovery-candidate/`; the fixed
candidate result is
`docs/evidence/allocator-recovery-20261228/live-combined-workspace.log.gz`.

Still open:

- Consumer-side failure injection between a failed buddy return and slot
  clearing is not yet proven. The parts hold the model borrow, so the
  integration fixture cannot mutate that model without an unsafe alias or a
  new production test hook; no such hook was added.
- Buddy failures after the preflight record/accounting commit remain open.
  Local/record divergence is now covered by the pool regression and mismatch
  evidence in `../../evidence/pool-inuse-20261229/`; other release failures
  remain subject to review.
- The whole-slab policy still needs a real production teardown caller and a
  pinned differential or an explicitly approved model contract. Multi-slab
  growth, cache flags, and all stale-handle consumers remain subject to the
  original `pool`/`files` gates.
- Constructor-time record/stride validation is present in `SlabMmStruct::new`
  and `SlabFileTable::new`, with undersized-record regressions in
  `rust/mm/mmap/tests/slab_mm_tests.rs` and
  `rust/fs/core/tests/slab_file_table_tests.rs`. Other geometry variants and
  the backed-store geometry gate remain subject to review.

## Pool record and initialization follow-up

The pool passes the cache constructor into freelist building. Pop, push
and rollback compare the prior head and count with one recorded pair.
[Regression evidence](../../evidence/mm-audit-20261229/README.md) covers
an injected stale head at unchanged inuse and constructor writes across
reuse. Release of a nonempty pool, policy flags and multislab allocation
remain open.

## PCP-drain preflight increment — 2026-12-30 (scratch)

The scratch candidate adds read-only prepare, all-zone trylock, split-geometry,
and selected-PCP-drain preflight before the SLUB record/accounting commit and
at the buddy free entry. The out-of-range PCP drain regression now preserves
the pool, page metadata, vmstat, PCP state, and slab membership on `BadRange`,
and a repaired retry returns the slab to the buddy. An unvisited bad PCP entry
remains a neighboring success control. See
[the focused evidence](../../evidence/pool-pcp-preflight-20261230/README.md).

This does not close the pool row. Later intrusive buddy-list failures,
consumer-side failure injection between buddy return and slot clearing,
whole-slab policy through a real production teardown caller, multi-slab growth,
cache flags, and all stale-handle consumers remain open. Live hotplug remains a separate gate.

## First-buddy list preflight increment — 2026-12-30 (scratch)

The next scratch increment validates the first buddy merge's migratetype and
both intrusive-list link resolutions read-only before the SLUB record/accounting
commit and at the buddy free entry. A corrupted `prev` link now returns
`CorruptList` without losing the pool, page metadata, vmstat, PCP state, or buddy
links; repairing it permits retry, while a valid-buddy control still succeeds.
See [the focused evidence](../../evidence/buddy-list-preflight-20261230/README.md).
Later merge iterations and the other boundaries above remain open; this does not
close `pool`, `files`, or `smp`.

## Second-buddy merge preflight increment — 2026-12-30 (scratch)

The next scratch increment walks same-migratetype buddy deletions in merge order
read-only. A corrupted second buddy's `prev` link now returns `CorruptList`
before the SLUB record/accounting and earlier buddy state are lost; repairing it
permits retry, and a valid-chain control still coalesces and releases. See
[the focused evidence](../../evidence/second-buddy-preflight-20261230/README.md).
Map-changing merges, later recovery, and the other boundaries above remain open;
this does not close `pool`, `files`, or `smp`.

## Final free-list insertion preflight increment — 2026-12-30 (scratch)

The next scratch increment validates the final merge plan's migratetype and
destination head `next` link read-only. A corrupted final free-list link now
returns `CorruptList` before the SLUB record/accounting, PCP state, page
metadata, free-area links, or counters are lost; repairing it permits retry,
and a valid-head control still releases. See
[the focused evidence](../../evidence/final-free-list-preflight-20261230/README.md).
Map-changing plans, later recovery, and the other boundaries above remain open;
this does not close `pool`, `files`, or `smp`.

## Map-changing reachability audit — 2026-12-30 (scratch)

The attempted usemap failure injection did not reach `change_pageblock_range`:
clearing the section pointer makes every migratetype read zero, eliminating the
cross-migratetype branch. The large-kmalloc dispatch was reached, but the free
returned `Ok(())`; this is a fixture limitation, not a passing recovery proof or
a new production defect. Experimental test edits were reverted. A future test
must preserve initial migratetype reads while independently failing the later
usemap write, or use another production-backed counterexample. See
[the audit evidence](../../evidence/map-changing-reachability-20261230/README.md).
The map-changing recovery gate remains open.
