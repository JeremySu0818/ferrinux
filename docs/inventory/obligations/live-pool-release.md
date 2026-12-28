# Pool release ownership and failure contract

Status: open (`pool` recheck). This is a source-audit finding, not a claimed
Linux differential or a completed repair. The unmodified pool and file-table
baselines pass 2/2 and 6/6; see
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
