# Pool PCP-drain preflight — pre-edit prediction

Pin: d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5. Scratch export only;
`/home/jeremy/ferrinux` and its active jobs are unchanged.

## Pinned branch and owner

`mm/slub.c:3522-3536` (`__free_slab`) clears the slab metadata, unaccounts the
cache, and then calls the void `free_frozen_pages`. The Rust mirror exposes
buddy errors. `free_slab` owns the SLUB record and `SlabVmstat`; `PoolParts`
owns the release handle and must remain retryable after a model error.

## Rust mismatch and distinguishing input

`rust/mm/slub/src/slab.rs::free_slab` calls `free_record` and `vmstat.unaccount`
before `BuddyObjModel::free_frozen_pages`. A nonempty PCP list can be visited by
the drain before the newly freed order-0 slab. Inject an out-of-range, aligned
PFN into the list immediately preceding the target PCP index. The old path
returns `BadRange` after clearing the record and subtracting the vmstat charge,
and also changes PCP bookkeeping before the error. The fixed path rejects the
bad drain entry read-only before any SLUB record/accounting mutation. Repairing
the injected PCP entry must permit a successful retry and buddy return.

Neighboring control: the existing zone-uninitialized release regression and the
normal pool release test must retain their current behavior. Later buddy-list
and `free_pages_prepare` failure legs remain separately open; this increment
does not claim full buddy-free atomicity or close the pool gate.
