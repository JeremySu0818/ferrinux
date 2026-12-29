# Dynamic SLUB cache registry — design constraints

## Status

`registry` remains **recheck**. This note records the source-derived design and a
reproduced counterexample; it is not an implementation or closure claim.

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` has no fixed cache
registry cap. `__kmem_cache_create_args` allocates a descriptor with
`kmem_cache_zalloc`, creates it with `create_cache`, and publishes it with
`list_add(&s->list, &slab_caches)` (`mm/slab_common.c:318-408`, `:232-264`).
`kmem_cache_destroy` unlinks the descriptor and releases it after the pinned
barriers and shutdown (`mm/slab_common.c:534-607`). The Rust mirror instead
owns `[KmemCache; CACHE_CAP]` (`rust/mm/slub/src/slab.rs:343-408`) and uses the
same ID to index `node_lists`, `barns`, `cache_sheaves`, and `sheaf_locks`
(`rust/mm/slub/src/sheaf.rs:913-1037`). `desc_zalloc` currently discards the
allocated descriptor address (`rust/mm/slub/src/init_chain.rs:203-239`), and
there is no Rust `kmem_cache_destroy` operation.

## Reproduced mismatch

A disposable test appended to the existing SLUB oracle mirror ran the normal
`kmem_cache_init`, seeded additional order-0 blocks, and issued 80 distinct
unmergeable `kmem_cache_create` requests. After the init chain's 43 caches,
21 creations succeeded with IDs 43 through 63. The next request failed with
`CacheRegistryOverflow` at 64 entries, despite remaining seeded buddy blocks.
The raw result is
`docs/evidence/registry-dynamic-storage/cap-repro.log.gz`; earlier fixture and
compile attempts are retained beside it and are not cap evidence.

The first observable consequence of the cap is a failed cache creation that
Linux can satisfy with memory. The deeper consequence is that simply growing
the registry array would make the parallel per-cache arrays index out of
bounds on the next allocation, flush, shrink, or shared-reader operation.

## Representation constraints

A correct replacement must preserve all of the following together:

1. **Stable identity and order.** Cache IDs used by slab records and per-cache
   state must remain valid for the cache lifetime. Creation iteration is
   oldest-to-newest for `find_mergeable`; teardown walks are newest-to-oldest.
   Destruction must not silently renumber live caches or leave a slab pointing
   at a released descriptor.
2. **One owner per cache.** The descriptor, node lists, barn, per-CPU sheaf
   state, and per-(cache, CPU) locks must have the same dynamic lifetime and
   growth transaction. Growing only `CacheRegistry` is not sufficient.
3. **Real allocation and failure atomicity.** Storage must come from a real
   allocator with genuine exhaustion behavior. A larger fixed array, a
   test-only `Vec`, or a fake allocation success is not acceptable. Growth or
   descriptor allocation failure must leave the prior registry, IDs, counts,
   lists, locks, and buddy ownership unchanged, with a successful retry.
4. **Destruction and reuse.** Implement the pinned barrier/shutdown/unlink/
   release sequence as far as the existing model supports it, including name
   and descriptor ownership. Define ID reuse explicitly; do not reuse a live
   ID or leave stale per-cache state.
5. **Borrow and concurrency safety.** Existing `get`/`get_mut` references and
   `SharedSlub` raw projections must not outlive a reallocation or destruction.
   Shared readers require the registry to remain read-only after initialization,
   or an explicit generation/locking protocol must be added.
6. **no_std and payload initialization.** The current crate is `#![no_std]`
   with `#![deny(unsafe_code)]`, and `SlubState::new()` is const for the
   payload static. A `Vec`-based design therefore needs a real global
   allocator, non-const initialization, and allocation-failure handling; it
   cannot be introduced only in host tests.

## Alternatives assessed

- **Larger `CACHE_CAP`:** rejected; it only moves the first failure and leaves
  the parallel arrays and lifecycle unchanged.
- **`alloc::vec::Vec` in the current tree:** rejected as a drop-in. There is no
  production global allocator, const initialization would change, and stable
  IDs/destruction/rollback are still unresolved. Host `std` allocation would
  not prove the kernel path.
- **Serialized records in `BackedObjectPool`:** viable in principle, following
  the file/VMA backed stores, but requires an intrusive ID list and
  closure-based mutation for every per-cache field. It is a substantial API
  migration, not a safe local edit.
- **Typed references into page bytes:** rejected without a lifetime and
  provenance redesign. Returning `&KmemCache` or `&mut NodeLists` into storage
  that can be reallocated, freed, or moved would be unsound.

## Next acceptable increment

Choose one representation and implement it through `desc_zalloc` and
`kmem_cache_create`, including a destroy path and all per-cache arrays. First
prove the 80-cache case with more than 64 simultaneously live caches, then
iterate in both orders, destroy and recreate entries, inject growth and
descriptor-allocation failure, and retry. Only after those transitions and the
shared-reader review pass should `registry` leave `work`.
