# Second-buddy merge preflight — pre-edit prediction

Pin: d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5. Scratch export only;
`/home/jeremy/ferrinux` and the running isolated Miri job are unchanged.

## Pinned branch and owner

`mm/slub.c:3522-3536` commits SLUB metadata/accounting before the void buddy
free. `mm/page_alloc.c` `__free_one_page_core` can delete several matching
buddies while coalescing. The Rust `free_slab` owns the SLUB record and
`SlabVmstat`; `PoolParts` owns the release handle.

## Rust mismatch and distinguishing input

Seed order-0 blocks at an even PFN and PFN+1, plus an order-1 block at PFN+2.
Allocate the first block as a pool slab. The first free merges PFN with PFN+1;
the next merge would delete the order-1 block at PFN+2. Corrupt that second
buddy's `prev` link to `LIST_POISON2`. The current first-iteration-only
preflight accepts the first valid deletion, but the real path then returns
`CorruptList` after SLUB and earlier buddy state has changed. The fixed path
validates the same-migratetype merge chain read-only before any mutation,
preserves all ownership, and permits repair plus retry. A neighboring fully
valid chain must still coalesce and release normally. Map-changing merges and
other recovery cases remain open; this is not a claim of complete atomicity.
