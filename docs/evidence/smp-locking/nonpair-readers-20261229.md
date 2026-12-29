# Non-pair record reader audit — 2026-12-29

Status: read-only analysis; no production change or closure claim.

## Observations and ownership

- `SharedSlub::slab_observation_on_cpu` and `slab_list_links_on_cpu` acquire
  the state read guard plus the node/model write guards before reading the
  packed counters, SL_partial, and list links. Whole-state writers are excluded
  by the state read guard, and model writers are excluded by the model guard.
- `SharedSlub::freelist_observation` takes the model guard and uses the atomic
  freelist/counters pair snapshot. It intentionally does not take the node
  guard; the pair operation is the synchronization mechanism for that read.
- The plain `PageObj` `next`, `prev`, `mapping`, and `flags` fields are not
  exposed through a lockless shared record API. Direct model access requires
  `&BuddyObjModel` or a mutable model owner, and the boot callers are
  serialized. I found no safe lockless production caller that would justify
  converting those fields or changing the page layout.

## Boundaries

This is not evidence that every possible non-pair reader is correct, and it
does not close the SMP row. Real scheduler/IRQ/hotplug execution and a separate
boot-state/zonelist producer for AP online integration remain open. The
all-online SLUB differential fixture must not be changed merely to make an AP
integration appear simpler.
