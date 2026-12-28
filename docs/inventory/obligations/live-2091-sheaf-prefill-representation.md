# Prefetch sheaf representation and Maple Tree integration

Status: open. This is a `vmas`/prefill prerequisite, not an `smp` closure claim.

## Pinned contract

`kmem_cache_prefill_sheaf` (`mm/slub.c:5191-5263`) accepts a requested size
larger than the cache's normal `sheaf_capacity`, allocates an empty sheaf with
that capacity, bulk-allocates the requested objects, and returns it. Normal
prefill selects a per-CPU spare or barn sheaf and drops the per-CPU lock before
allocation/refill. `kmem_cache_refill_sheaf` (`:5333-5372`) retains the original
pointer and any partial objects on failure; oversize replacement publishes the
new pointer only after successful prefill and returns the old sheaf afterward.
`kmem_cache_return_sheaf` (`:5275-5317`) flushes/frees oversize or pfmemalloc
sheaves and otherwise installs or refills/returns them under the documented
barn rules. Maple Tree consumers are `mt_get_sheaf`, `mt_refill_sheaf`, and
`mt_return_sheaf` (`lib/maple_tree.c:147-160`), with allocation/cleanup in
`mas_alloc_nodes`/`mas_empty_nodes` (`:1037-1100`).

## Current Rust gap

`rust/mm/slub/src/sheaf.rs` has no prefill/refill/return entry family.
`Sheaf` has a fixed `[u64; SHEAF_CAP]` object array and no `pfmemalloc` member,
and `SheafPool::alloc` rejects `capacity > SHEAF_CAP`. `refill_sheaf_from_barn`
is also absent; `Barn::sheaf_partial` remains unused. The normal `refill_sheaf`
size/capacity guards are safe-boundary checks, not an oversize implementation.

A distinguishing input is a request for 65 objects with `SHEAF_CAP = 64`.
The pin takes the oversize branch at `mm/slub.c:5201-5222`, allocates a sheaf
with capacity 65, and bulk-allocates 65 objects. A naïve Rust wrapper through
`SheafPool::alloc` instead returns `SheafCapacityTooLarge(65)`; the fixed
`[u64; 64]` representation cannot hold the request. The scratch reproducer and
log are `oversize-prefill-pool.patch` and `oversize-prefill-pool.log.gz` under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/`.

## Required acceptance cases

1. Zero request returns no sheaf; null refill handle returns `-EINVAL` without
   state changes.
2. Oversize prefill success allocates and owns exactly the requested objects;
   oversize allocation failure frees only the new empty sheaf and leaves any
   old pointer unchanged.
3. Normal prefill failure flushes/frees the selected sheaf after dropping the
   per-CPU lock. Existing-sheaf refill failure returns `-ENOMEM` with the
   original pointer and already-added objects retained, without an implicit
   flush/free.
4. Barn refill moves from the partial source and then full-list sources in
   order. A short source supply returns false while retaining transferred
   objects and all barn membership changes; the caller must not roll them back.
5. Return covers fast spare installation, slow refill success, barn-full or
   refill failure, and oversize/pfmemalloc flush/free with lock and ownership
   restoration. Maple Tree error cleanup must return the original sheaf once.
6. `kmem_cache_alloc_from_sheaf_noprof` (`mm/slub.c:5387-5411`) returns `NULL`
   for an empty prefetched sheaf without falling back to the slab cache. With
   objects `[A, B]` and size 2, it returns `B`, then `A`, then `NULL`, reducing
   size after each successful pop; `kmem_cache_sheaf_size` (`:5413-5416`) must
   observe those same sizes. The per-CPU main sheaf is not a fallback source.
   If the main contains `C`, a naïve fallback returns `C` on the third call;
   the pin instead returns `NULL` and leaves that main sheaf unchanged.
   `mas_pop_node` (`lib/maple_tree.c:1012-1029`) then calls `memset(ret, ...)`
   without a null check, so its valid precondition is a nonempty prefetched
   sheaf guaranteed by `mas_alloc_nodes`. The Rust consumer must fail loudly
   before that memset on an empty or failed allocation; it must not reproduce
   the pin's invalid-null dereference.
7. Repeated `mas_empty_nodes` cleanup is idempotent. The first call returns or
   frees the owned sheaf and single allocation, then clears both pointers
   (`lib/maple_tree.c:1089-1100`); a second call has no ownership and must not
   double-free. A refill failure leaves the original pointer for that cleanup.
8. Oversize release first flushes any unused objects, then calls
   `free_empty_sheaf`: the charged sheaf-memory object is returned to its source
   cache exactly once and the pool slot is released exactly once. Test a
   nonzero `charged_obj`/`mem_cache_id` as well as directly allocated slots with
   no charging address; do not replace this with an unowned `Box` or array free.
9. A single-node request (`node_request == 1`) uses `mt_alloc_one`, not a sheaf
   (`lib/maple_tree.c:1042-1054`). If that allocation fails, `mas->err` becomes
   `-ENOMEM`, `mas->alloc` remains null, and `node_request` remains 1 for
   `mas_empty_nodes` to clear. A sheaf fallback would change both the allocation
   family and the failure-ownership path.

The representation must support oversize storage and pfmemalloc state without
bypassing normal-sheaf bounds or silently changing the existing layout.

The live representation now supports oversize charged storage without changing
the normal inline layout. `oversize_charged_storage_release_ownership` allocates
a 65-object sheaf through kmalloc-1k, accesses index 64, releases through
`free_empty_sheaf`, and verifies exactly-once source-freelist ownership and
second-release rejection. `oversize_size_overflow_fails_before_charge` verifies
that an unrepresentable size fails before charging or changing pool state. The
correction and raw evidence are `oversize-representation-live.patch.gz`,
`oversize-representation-live.log.gz`, and
`oversize-representation-20261228-summary.txt`; earlier scratch experiments are
retained separately. A further scratch pool-overflow case verifies the original
`SheafPoolOverflow`, exactly-once charged-object return, and successful retry
after freeing a slot (`oversize-pool-overflow-scratch.log.gz` and
`oversize-pool-overflow-affected-scratch.log.gz`). The live regression is
`oversize_pool_overflow_releases_charge`, with results in
`oversize-pool-overflow-live.log.gz` and `oversize-pool-overflow-20261228-summary.txt`.
The pop APIs remain scratch-only because no Rust Maple Tree
consumer exists yet. A scratch LIFO pop regression now covers `B`, `A`, then
`None`, and verifies that an empty prefetched sheaf does not fall back to a main
sheaf containing `C`; the fallback mutant returns `Some(0xC)` and consumes that
main sheaf. Full prefill/refill/return still requires safe owned bulk refill/free
access, pfmemalloc handling, and a real Maple Tree consumer. Do not replace the
representation with an unowned `Box`, an unsafe model slice, or a larger fixed
array.
Detailed caller analysis is in
`docs/evidence/smp-locking/scheduler-ownership-next.md`.
