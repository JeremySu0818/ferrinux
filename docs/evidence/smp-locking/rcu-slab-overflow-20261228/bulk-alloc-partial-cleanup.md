# Bulk allocation partial-failure cleanup — 2026-12-28

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Counterexample

Pinned `kmem_cache_alloc_bulk_noprof` takes `i` objects from the per-CPU
sheaf and calls `__kmem_cache_alloc_bulk` for the remainder
(`mm/slub.c:7611-7618`). If that slow allocation fails, the public caller
frees the `i` fast-path objects before returning false (`:7619-7623`);
`__kmem_cache_alloc_bulk` separately frees any partial slow-path prefix
(`:7550-7560`).

The scratch fixture allocates two objects from slab 921, places only the first
in the per-CPU main sheaf, detaches the slab from the node partial list to model
the pin's valid off-partial-slab branch, and leaves no buddy blocks. A two-object
request therefore takes one fast-path object and fails the slow refill. The pin
predicts `false`, an empty main sheaf, and the first object returned to slab 921:
`inuse=1`, freelist head `0 -> 2`, and the slab remains off the partial list.
The second object remains allocated.

## Result and negative control

The current Rust implementation passes the scratch case. A disposable mutant
changing only the public `if i > 0` cleanup to `if false` fails with
`(inuse, freelist_head, on_partial) = (2, 2, false)` instead of
`(1, 0, false)`, proving that the observation distinguishes the cleanup.
The reproducer and logs are `bulk-alloc-partial-repro.patch`,
`bulk-alloc-partial-mutant.log.gz`, and `bulk-alloc-partial-after.log.gz`.

This is coverage evidence, not a newly discovered production mismatch and not
live SMP proof. The regression has now been promoted to `free_tests` as
`bulk_alloc_partial_failure_frees_fast_path_object`; the complete target passes
23/23 in debug and release. The scratch reproducer and mutant logs are retained
as the negative control. Fresh workspace and Miri gates for the promoted test
are required.
