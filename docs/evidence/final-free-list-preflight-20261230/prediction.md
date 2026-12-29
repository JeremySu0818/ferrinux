# Final free-list insertion preflight — pre-edit prediction

Pin: d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5. Scratch export only;
`/home/jeremy/ferrinux` and the isolated Miri job are unchanged.

## Pinned branch and owner

`mm/slub.c:3522-3536` commits SLUB metadata/accounting before the void buddy
free. `mm/page_alloc.c` `__free_one_page_core` finishes with
`__add_to_free_list`; its `list_add` resolves the destination head's `next`
link. `free_slab` owns the SLUB record and `SlabVmstat`; `PoolParts` owns the
release handle.

## Rust mismatch and distinguishing input

Allocate a single order-0 pool slab with no free buddy. Corrupt the destination
`free_area[0].free_list[mt].next` link to `LIST_POISON1`. The current
merge-chain preflight finds no buddy and accepts the path, but the real final
`add_to_free_list` returns `CorruptList` after SLUB record/accounting, PCP, and
page metadata have changed. The fixed path validates the final head link and
migratetype read-only before any mutation, preserves all ownership, and permits
repair plus retry. A neighboring valid-head control must still release
normally. Later merge/recovery cases remain open.
