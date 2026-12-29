# First-buddy list preflight — pre-edit prediction

Pin: d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5. Scratch export only;
`/home/jeremy/ferrinux` and the isolated Miri job are unchanged.

## Pinned branch and owner

`mm/slub.c:3522-3536` (`__free_slab`) clears SLUB metadata and unaccounts before
its void buddy-free call. `mm/page_alloc.c` `__free_one_page_core` accounts the
free pages and then deletes a matching free buddy from its intrusive list. The
Rust `free_slab` owns the SLUB record and `SlabVmstat`; `PoolParts` owns the
release handle.

## Rust mismatch and distinguishing input

Seed two adjacent order-0 buddy blocks, allocate one as a pool slab, and corrupt
the other buddy's `prev` link to `LIST_POISON2` while leaving its `next` link
valid. The old Rust path reaches `del_page_from_free_list` after the SLUB record
and vmstat commit and returns `CorruptList` with ownership already lost. The
fixed path validates the first buddy's migratetype and both list-link resolutions
read-only before any SLUB/PCP mutation, returns the same model error, preserves
all ownership, and permits repair plus retry. A neighboring uncorrupted buddy
control must still release normally. Later merge iterations and other intrusive
list failures remain open; this is not a claim of complete buddy-free atomicity.
