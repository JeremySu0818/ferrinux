# Production shared refill conflict regression — 2026-12-28

Base implementation `8c7a0e00104133e0d7039d57e17d1a89cec60f2d`;
pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
This is a partial `smp` increment, not closure of the SMP ownership gate.

## Contract and counterexample

The pin detaches the complete freelist in `__refill_objects_node`
(`mm/slub.c:7361-7430`).  If objects remain, `__slab_try_return_freelist`
makes one optimistic attempt (`mm/slub.c:5764-5791`).  A concurrent free can
change the pair before its CAS; the failed attempt then takes the tail walk
and `__slab_free(head, tail, count)` fallback at `:7408-7412`.  The fallback
must merge the complete remainder onto the current freelist, not drop it or
restart the optimistic operation.

The regression uses a 64-object slab with objects 0 and 1 allocated and the
62-object chain `2 -> ... -> 63` detached.  It snapshots the full pair, then
frees object 0 through the real `kmem_cache_free_on_cpu` slow caller (the
slab's `pfmemalloc` flag prevents the PCS fast path).  The stale snapshot is
used for the one-attempt operation.  The predictions derived from the pin
are:

- no concurrent free: optimistic return succeeds, `inuse=2`, head `2`, and
  the chain ends in NULL;
- concurrent free before the stale CAS: optimistic return returns `false`,
  the fallback runs, `inuse=1`, head `2`, and the chain is
  `2 -> ... -> 63 -> 0 -> NULL`;
- dropping only the fallback leaves `(freelist=0, inuse=63)`, which is the
  first distinguishing observation.

The neighboring no-conflict control is run in the same test.  The test uses
no production fault-injection hook and no synthetic CAS result.

## Implementation

- `return_refill_remainder` in `rust/mm/slub/src/sheaf.rs` keeps the
  optimistic attempt and fallback together and is called by the live
  `__refill_objects_node` path.
- `return_refill_remainder_with_snapshot` exposes the same operation with
  the caller's pre-CAS pair.  `SharedSlub` exposes ordinary and snapshot
  forms through its existing node/model ownership helper.
- `freelist_observation` and `freepointer_observation` return owned snapshots
  under the state read guard and model guard.  They do not expose backing
  references and do not claim node-list exclusion for model-only fields.

## Verification

The corrected focused target passed `3/3` in debug and release.  Full SLUB
debug and release each passed `275` tests across 28 targets; formatting and
Clippy passed.  Logs:

- `slub-debug-refill-conflict.log.gz`
- `slub-release-refill-conflict.log.gz`

The staged workspace gate passed `1887` tests with exit 0:
`../workspace-refill-conflict-20261228.log.gz`.

The pinned controls passed with exit 0: SLUB init `2583` identical dump
lines, reclaim `25` scenarios, SMP `7`, and offline `6`.  Their logs are
`oracle-*-refill-rerun.log.gz` in this directory.  These controls exercise
the existing serialized mirror; they are not a direct differential for the
new shared snapshot entry.

The disposable negative control applies
`refill-conflict-production-mutant.patch`, which removes only the snapshot
fallback.  `refill-conflict-production-mutant.log.gz` records the expected
failure `(0, 63)` instead of `(2, 1)`.

Miri job `1331f1ee2a9b` was launched for the full SLUB SMP group and
`sheaf_tests` from the staged snapshot.  Its result is pending in this
record; no Miri pass is claimed here yet.

## Observations and remaining gaps

Internal observations cover the actual record pair, every detached
freepointer through the terminal link, partial-list membership/order, and
node-lock/IRQ/preemption restoration.  The external model observations cover
the slow-free caller's successful return and the optimistic/fallback boolean
counterpart of the pin's boolean result.

A real thread interleaving, a direct pinned-C execution of the new snapshot
entry, independent model concurrency, the unlocked empty-sheaf replacement
window, and live scheduler/IRQ callers remain open.  The shared refill still
holds the model guard for the whole operation; this test does not establish
live SMP execution.  The pinned prefill/return/refill API family
(`kmem_cache_prefill_sheaf`, `kmem_cache_return_sheaf`,
`kmem_cache_refill_sheaf`, `kmem_cache_alloc_from_sheaf_noprof`, and
`kmem_cache_sheaf_size`) also has no Rust entry and remains unimplemented.
The `smp` row remains `recheck`.

## Next bounded milestone

Implement the prefill/return/refill API family only with a real caller and
ownership coverage. First represent the prefill `pfmemalloc` state and cover
oversize allocation, regular refill failure, replacement, spare/barn return,
LIFO allocation to empty, and size queries. Do not add getter-only stubs or
claim SMP closure without live scheduler/IRQ execution and a pinned differential.
