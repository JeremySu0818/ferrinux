# Scheduler and sheaf ownership split — next implementation unit

## Current boundary

`SharedSlub` stores one `SlubState` and one `BuddyObjModel` behind a whole-state
read/write guard.  That is a serialized ownership foundation, not an SMP
scheduler.  `SlubState` also contains the cache registry, sheaf pool, node
lists, barns, per-CPU sheaf records, CPU IRQ/preemption state, RCU queues, and
flush state.  A shared `&SlubState` therefore cannot be used to mutate one
CPU's sheaf while another CPU mutates node or buddy state.

## Required ownership domains

1. **Per-CPU execution owner.**  Own the selected `cache_sheaves[cache][cpu]`,
   its `sheaf_locks[cache][cpu]`, and `cpus[cpu]`.  The owner carries an explicit
   CPU identity and the active local-lock/preemption token.  IRQ save/restore
   remains with the delivery owner through `release_delivery`.
2. **Shared node owner.**  Own `node_lists[cache]` and `barns[cache]` under the
   pinned node/barn locks.  The sheaf pool is shared allocator storage, not a
   per-CPU field; slot allocation and release need an explicit shared ownership
   protocol rather than an unsynchronized `&mut SheafPool`.
3. **Buddy/model owner.**  Own `BuddyObjModel` and its `PageData` backing bytes
   for freepointer writes and buddy allocation/free.  A node-list guard must not
   be used as a substitute for the backing-byte ownership guard.

When a caller holds the per-CPU sheaf lock, the intended acquisition order is
per-CPU sheaf lock, node-list lock, barn lock, then buddy/model guard. The pin
explicitly drops and reacquires that lock for empty-sheaf allocation; every
such drop needs an explicit reacquisition token so cleanup cannot unlock a
different owner. Refill entry points do not universally hold that lock: both
`__pcs_replace_empty_main` and `kmem_cache_prefill_sheaf` drop it before
refilling, so a per-CPU token is caller-dependent rather than a blanket
refill precondition.

## Distinguishing case

Two CPUs allocate and free objects from the same cache with independent main
sheaves while one CPU collects a node-partial prefix and the other writes a
freepointer.  A naïve shared `&SlubState` aliases the sheaf pool and page
backing.  The required result is independent per-CPU object identity, a coherent
node-partial chain, and no lost object or slot on trylock decline, overflow, or
rejected RCU handoff.

`__slab_free` and optimistic return need the node owner plus buddy/model guard.
Partial collection and refill need the node owner plus buddy/model guard; a
per-CPU owner is additionally required only on paths that actually hold the
sheaf lock, such as `alloc_from_pcs`, not as a blanket refill precondition.
Owned deferred batches retain their entries on failure; IRQ restoration
precedes delivery-owner release, and node/sheaf ownership is rolled back or
retained explicitly on every error path.

## Gate

Do not close `smp` from this design or from host tests alone.  Closure requires
live per-CPU scheduler/IRQ callers, independent internal memory-path and
external differentials, failure injection, and the applicable Miri/VM evidence.

## Source audit — 2026-12-28

The pinned call sequence supplies the ownership boundaries for the next
regression. `alloc_from_pcs` takes the per-CPU sheaf trylock at
`mm/slub.c:4850`; an empty main enters `__pcs_replace_empty_main`, which
uses barn operations at `:4749`/`:4764`, drops that lock at `:4768`, and
reacquires it at `:4794`. Partial collection takes `n->list_lock` at
`:3836-3839` and releases it at `:3884`. `__slab_free` takes the same node
lock speculatively at `:5850`, then releases it before `discard_slab` at
`:5902-5904`. Optimistic return takes the node lock at `:5781` and adds the
slab at `:5788` only after a successful freelist update. The refill callers
at `:4768`/`:4794` and `:5225`/`:5244` also confirm that the per-CPU lock is
dropped before `refill_sheaf`; `refill_objects` itself takes no per-CPU lock.

At this revision `SharedSlub` exposes deferred-queue and observation methods,
but no shared `alloc_from_pcs`, `kmem_cache_free`, `__slab_free`, or
partial-allocation entry point. The two-CPU case below is therefore a required
production integration test, not evidence that a current shared caller already
races. The existing `&mut SlubState`/`&mut BuddyObjModel` entry points remain
serialized and must not be presented as SMP proof.

### Distinguishing fixture and predictions

Use one cache with two independent per-CPU main sheaves containing distinct
object identities. CPU 0 collects a multi-slab node-partial prefix while CPU 1
slow-frees an object from another slab and writes its freepointer. A wrong
implementation that shares only the node-list guard but not the buddy/model
owner can lose the freepointer write or duplicate a partial-list transition.

The pin predicts: each CPU pops its own main-sheaf object once; the partial
prefix moves exactly once in head order; the slow free links the freed object
to the old freelist head; and no object or sheaf slot is lost. On a sheaf or
node trylock decline, the corresponding main size and partial chain remain
unchanged. On an optimistic-return conflict, the record and partial chain
remain unchanged and the caller takes the fallback. On RCU handoff overflow,
the detached slab and its queued order remain owned by the continuation.

The next implementation must expose explicit per-CPU owner tokens and separate
node/barn and buddy/model guards through those live callers. A serialized
whole-state wrapper or a host-only replay cannot discharge this gate.

## Fast-path ownership increment — 2026-12-28

`SharedSlub::alloc_from_pcs_on_cpu` now implements the non-empty main-sheaf
fast path with an explicit per-(cache, CPU) owner and preemption bracket. The
only mutable state field on that path is `sheaf_pool`, protected by a separate
writer guard; per-CPU records are read under their owner. Empty-main replacement
still uses the existing whole-state write guard and `with_cpu`/`alloc_from_pcs`
path. That fallback is deliberately not claimed lock-free: node/barn/model
ownership and the unlocked replacement window remain open for the next split.
Guarded observers expose main/spare IDs, main sizes, and lock ownership for
failure inspection without returning the large owner objects by value. A
scratch pinned-C differential exercised this new entry through the ordinary
allocation sequence: **120 dump lines and 10 allocations were byte-identical**.
A disposable wrong-CPU mutant diverged in object identities, slab counters, and
per-CPU sheaf state, confirming the comparison is outcome-live. Scenario, dumps,
logs, reproducer, and patch are under
`rcu-slab-overflow-20261228/` with the `shared-alloc` prefix. Final-snapshot
Miri `defer_tests` passed **41/41 with `matches_index=true`**, and the repository
harness passed 41 tests. Live per-CPU scheduler/IRQ execution and the remaining
node/barn/model split remain open.

## Slow-free field split — 2026-12-28

`SharedSlub::kmem_cache_free_on_cpu` retains the serialized PCS fast check and
uses a field-split `SharedFreeState` for the slow path. A node guard owns
node lists, RCU, vmstat, and restore-error state; an independent model guard
owns the buddy model. The generalized `SlabFreeState` interface reuses the
existing `__slab_free` and deferred-release logic rather than duplicating it.
A lock-held pinned-C differential matched **116 dump lines, 10 allocations,
and 3 frees**; a disposable skip-slow-free mutant diverged in `inuse` and
partial-list membership. SLUB debug/release passed **270 tests each**, and the
staged workspace gate passed **1,882 tests**. Final-snapshot Miri job `e0c90ff111e5` passed **43/43 with
`matches_index=true`**, and the repository harness passed 41 tests. Live
scheduler/IRQ execution and the remaining replacement/ownership work stay open.
A compile-fail probe also confirmed that
an external `SlabFreeState` implementation is rejected by the sealed supertrait
(`sealed-trait-misuse.log.gz`).

## Optimistic-return field split — 2026-12-28

`__slab_try_return_freelist` and `try_return_freelist_with_snapshot` now use
the same sealed state interface as the slow free. `SharedSlub` exposes both
wrapper and snapshot-form entries through `with_shared_free_state`, preserving
one CAS attempt, TAIL insertion only after success, and node-lock/IRQ
restoration on every outcome. The stale-snapshot regression verifies that a
concurrent free leaves the pair and partial list unchanged; the success
regression verifies TAIL re-add and lock restoration. SLUB debug/release passed
**272 tests each**, and the staged workspace gate passed **1,884 tests**. Miri
job `17df357afa65` is preliminary because the shared guard helper was restaged;
a final-snapshot run is required. A direct pinned-C differential for the new
shared optimistic-return entries also remains open; the reclaim and SMP oracle
controls do not exercise those entries. Live scheduler/IRQ execution and the
remaining replacement/ownership work stay open.

## Partial-collection field split — 2026-12-28

`get_partial_node_bulk` and `get_partial_node_bulk_with_flags` now use the
sealed `SlabFreeState` interface instead of requiring whole `SlubState`.
`SharedSlub` exposes both forms through `with_shared_free_state`, so the
same scan, wrapping counter arithmetic, prefix validation, bulk move, and
lock/IRQ restoration run under the independent node and buddy-model guards.
A guarded `slab_list_links_on_cpu` observer keeps link inspection within those
owners.

The new `smp_partial_collection` regression uses two independent CPU main
sheaves, a three-slab node-partial list, and a forced slow free. It checks
distinct object identities, the exact two-slab detached prefix and NULL
boundaries, the remaining node chain, slow-free counters, sheaf sizes, and
lock/IRQ restoration. The test passed natively in debug and release and in 25
repeated scheduling runs. The staged workspace gate passed **1,885 tests**;
SLUB debug and release each passed **273 tests**. Pinned SMP (**7 scenarios**)
and reclaim (**25 scenarios**) differential harnesses remained byte-identical.
The final candidate receipts are `workspace-partial-shared-final.log.gz`,
`slub-debug-partial-final.log.gz`, `slub-release-partial-final.log.gz`,
`oracle-smp-partial-final.log.gz`, and `oracle-reclaim-partial-final.log.gz`;
earlier `partial-shared` logs are superseded snapshots. A disposable mutant
that removed only `model_guard` from `with_shared_free_state` still passed
natively (`partial-model-guard-mutant.log.gz` and `.patch`). Both shared
operations hold the node guard, so this is a vacuous control for independent
model concurrency; a model-only caller or observer remains required. This is
not an SMP closure result. A separate wrong-prefix mutant that moved only one
slab failed at `pc.len` 1 versus 2 (`partial-wrong-prefix.log.gz` and `.patch`),
confirming the functional prefix observation. Focused final-snapshot Miri job
`7c60b2a45c3a` passed `smp_partial_collection` **1/1** with exit 0 and
`matches_index=true`; raw evidence is `miri-partial-focused-*.gz`,
`miri-partial-focused-results.json`, and `miri-partial-focused-job.json`.
Defer job `9e82199e96ca` passed **43/43**, and small SMP batch `c0de15ac6129`
passed **45/45**, both with `matches_index=true`; evidence is in
`miri-defer-current-*` and `miri-smp-small-current-*`. Sheaf Miri remains
required. Preliminary job `17df357afa65` has a stale snapshot. The existing
oracle corpora exercise the serialized mirror, not the new `SharedSlub`
wrapper, so a direct pinned-C differential for that wrapper remains open.
Live scheduler/IRQ execution and the remaining refill/replacement ownership
work stay open.

## Shared node-refill field split — 2026-12-28

`free_refill_remainder`, `__refill_objects_node`, and
`__refill_objects_node_with_flags` now use the sealed `SlabFreeState` interface.
`SharedSlub` exposes both node-level forms through `with_shared_free_state`, so
collection, detach, optimistic return, remainder free, and the final partial
splice reuse the pinned memory path under the node and buddy-model guards. The
full `refill_objects` wrapper remains serialized because its new-slab fallback
needs additional allocation state. The pin drops the per-CPU sheaf lock before
`refill_sheaf`; no blanket per-CPU refill token is required.

The `smp_partial_collection` regression now exercises both shared forms with
`max=1`: one object is copied and each 62-object remainder returns to the
partial tail, producing the expected `[second, third, first]` and subsequent
`[third, first, second]` chains with restored lock/IRQ state. The staged
workspace gate passed **1,886 tests**; SLUB debug and release each passed
**274 tests**, and 25 repeated scheduling runs passed. Formatting and Clippy
passed. Pinned init (**22 scenarios**), SMP (**7**), reclaim (**25**), and
offline (**6**) differential harnesses remained byte-identical. Current Miri
job `e9d926078356` passed **45/45** (2 partial/refill + 43 defer), and small
batch `1edd6c79c096` passed **45/45**, both with `matches_index=true`; evidence
is in `miri-refill-combined-*` and `miri-refill-small-targets-*`. Sheaf Miri
remains required; preliminary job `17df357afa65` is stale. A direct shared
conflict differential and independent model concurrency remain open.

## Shared refill conflict next case

The remaining distinguishing case is an optimistic conflict during a shared
node refill. Verify that the detached remainder takes `free_refill_remainder`,
not `__slab_free`'s retry loop, and that copied, returned, freed, and still-owned
object sets and any RCU continuation retain their owners. A trylock decline must
leave the main size, output buffer, and partial chain unchanged. A scratch-only
one-shot CAS conflict plus a valid concurrent free passed with the expected
remainder chain and `inuse=1`; skipping the fallback failed with `inuse=63`.
See `refill-conflict-scratch.md` and its logs/patches. This is not a production
hook or live SMP proof; a real interleaving regression and direct pinned-C
differential remain open. The full `refill_objects` wrapper and the unlocked
empty-sheaf replacement window remain separate serialized fallbacks, not
evidence of live SMP ownership.

## Production refill conflict regression — 2026-12-28

`return_refill_remainder` now keeps the live node-refill caller's optimistic
attempt and fallback in one production operation.  Its snapshot form and the
corresponding `SharedSlub` entries exercise a stale pair after a real slow
free, with a no-conflict neighboring control.  The regression checks the
complete remainder chain, record pair, partial-list order, and lock/IRQ
restoration.  A disposable one-line mutant that skips only the snapshot
fallback fails at `(freelist=0, inuse=63)` instead of `(2, 1)`.

The focused target passed 3/3; SLUB debug and release each passed 275 tests,
and the staged workspace gate passed 1887.  The pinned init, reclaim, SMP,
and offline controls passed (2583 dump lines, 25, 7, and 6 scenarios
respectively).  Details and raw logs are in
`rcu-slab-overflow-20261228/refill-conflict-production.md`.

The reader audit found no new aliasing in the added model-only observers:
atomic pair readers take the model guard, while list/backing readers retain
node plus model exclusion.  However, whole shared refill operations still
hold the model guard for their complete duration.  A real thread interleaving,
independent model concurrency, a direct pinned-C differential for the new
snapshot entry, non-pair reader closure, and live scheduler/IRQ callers remain
open.  Miri job `1331f1ee2a9b` was launched for the full SLUB SMP group and
`sheaf_tests`; its result is pending in this record.

## Prefill and oversize counterexample — source audit

Pinned `refill_sheaf` (`mm/slub.c:2877-2897`) is called with a sheaf whose
capacity is the cache's normal `sheaf_capacity`; it is not the oversize
replacement API. The oversize path is `kmem_cache_refill_sheaf` at
`:5333-5372`: a request larger than `sheaf->capacity` allocates a new prefetched
sheaf, returns the old sheaf only after that prefill succeeds, and replaces the
caller's pointer. A null `sheafp` or `*sheafp` returns `-EINVAL` without a
state transition.

The distinguishing input is a normal four-object sheaf with `size=5` requested
through `kmem_cache_refill_sheaf`. The pin takes the oversize replacement path;
a direct `refill_sheaf` call would instead have a negative signed `to_fill` and
is outside that helper's caller precondition. Rust's public `refill_sheaf` now
rejects `size > capacity` and `to_fill > SHEAF_CAP` as fail-loud safe-boundary
guards, without implementing the pin's oversize replacement semantics. There
is still no `kmem_cache_refill_sheaf` or prefill caller to select the correct
path. Do not silently redefine the pin by adding an arbitrary underflow
result. The missing prefill/return/refill API family remains the blocker for
this counterexample and for pfmemalloc return ownership.

The failure cases are independent observations: `size=0` returns `NULL` from
prefill; a null refill handle returns `-EINVAL`; if oversize prefill fails, the
old `*sheafp` remains unchanged and is not returned or freed. If an existing
oversize sheaf has enough capacity but bulk refill fails, `-ENOMEM` is returned
with any already-added objects retained and the original pointer unchanged.
Only a successful new prefill transfers the old sheaf through
`kmem_cache_return_sheaf` and publishes the replacement pointer.

The real prefill consumer is `lib/maple_tree.c`: `mt_get_sheaf` calls
`kmem_cache_prefill_sheaf`, `mt_refill_sheaf` calls `kmem_cache_refill_sheaf`,
and `mt_return_sheaf` calls `kmem_cache_return_sheaf` (`:137-160`). Rust has no
Maple Tree implementation yet, so this is a `vmas` integration dependency and
must not be used to claim `smp` closure. `mas_alloc_nodes` checks the existing
sheaf size, calls `mt_refill_sheaf` on a shortfall, maps failure to `-ENOMEM`,
and `mas_empty_nodes` returns the sheaf (`:1037-1100`). The prefill API and its
Maple Tree consumer remain open. In addition, pinned `refill_sheaf_from_barn`
(`mm/slub.c:5091-5152`) moves objects from `barn->sheaf_partial` and full-list
sheaves under `barn->lock`, updating both sheaf sizes and barn membership. Rust
currently leaves `Barn::sheaf_partial` at `SHEAF_NONE` and has no corresponding
operation; prefill therefore needs that producer and its failure/ownership
rules, not just a new public wrapper. If barn refill moves only a prefix and
then runs out of sources, the pin returns false with the transferred objects
and updated barn lists retained; the caller must not roll them back or free the
destination twice. Oversize prefill failure frees only the newly allocated
empty sheaf, while normal prefill failure flushes/frees the selected sheaf and
leaves the per-CPU lock released. These are required regression cases for the
next prefill unit. For `kmem_cache_return_sheaf` (`:5275-5317`), the no-spare
fast path installs the returned sheaf under the per-CPU lock; the slow path
refills with `NOMEMALLOC|NOWAIT` and puts a full sheaf on the barn only after
success. Oversize or pfmemalloc sheaves are always flushed and freed. Regression
cases must cover fast return, slow refill success, barn-full/refill failure, and
oversize/pfmemalloc return, including lock and ownership restoration.

## Maple Tree caller ownership — source audit

The real consumers are `mt_get_sheaf`, `mt_refill_sheaf`, and `mt_return_sheaf`
(`lib/maple_tree.c:147-160`), which call the SLUB prefill/refill/return API with
`maple_node_cache`; return uses `GFP_NOWAIT`. `mas_alloc_nodes` (`:1037-1087`)
uses a single `mt_alloc_one` only when `node_request == 1`. For a multi-node
request it frees any stale single allocation, reuses an existing sheaf when
`kmem_cache_sheaf_size` already covers the request, and otherwise calls refill
or prefill. A refill/prefill failure sets `mas->err = -ENOMEM` but leaves the
original sheaf pointer and outstanding request for `mas_empty_nodes` to clean
up; only success clears `node_request`.

`mas_empty_nodes` (`:1089-1100`) clears the request, returns the sheaf through
`GFP_NOWAIT`, and frees any single allocation. `kmem_cache_alloc_from_sheaf_noprof`
(`mm/slub.c:5387-5411`) pops the LIFO tail and has no slab-cache fallback when
the prefetched sheaf is empty. Thus the next Rust unit must model the sheaf as
an owned prefetch allocation, not as an ordinary per-CPU main sheaf, and must
test partial refill retention, error retry/cleanup, and empty-sheaf allocation
failure independently.

`refill_sheaf_from_barn` (`mm/slub.c:5091-5152`) takes the barn partial sheaf
first and then full-list sources until the destination is full or sources are
exhausted. A source with remaining objects stays as `barn->sheaf_partial`; an
empty source moves to the empty list. A short source supply returns false but
retains all transferred objects and barn membership changes. The pfmemalloc
wrapper at `:5154-5179` may retry with the original GFP flags and marks the
sheaf `pfmemalloc`; return must flush/free that flagged sheaf rather than
installing it as a normal spare.

### Failure-ownership distinctions

`kmem_cache_prefill_sheaf` and `kmem_cache_refill_sheaf` must not share one
cleanup rule. A normal prefill failure flushes and frees the selected sheaf
after the per-CPU lock has been dropped (`:5244-5259`). In contrast, refilling
an existing sheaf returns `-ENOMEM` with the original `*sheafp` unchanged and
any objects already added retained; this function does not flush or free that
sheaf (`:5345-5358`). If oversize replacement prefill fails, the old sheaf is
likewise unchanged and is not returned or freed; only the newly allocated empty
sheaf is released by the prefill failure path. A successful replacement returns
the old sheaf through `kmem_cache_return_sheaf` and publishes the new pointer
only afterward (`:5366-5372`). Maple Tree's error path must preserve that
original pointer for `mas_empty_nodes`, including when the pfmemalloc retry has
changed the sheaf's flag or size.

The current representation also makes the oversize prerequisite explicit:
`Sheaf` has a fixed `[u64; SHEAF_CAP]` object array and no `pfmemalloc` member
(`rust/mm/slub/src/sheaf.rs:205-244`), while `SheafPool::alloc` rejects
`capacity > SHEAF_CAP` (`:305-312`). Oversize prefill therefore needs a separate
dynamically sized prefetch representation or an explicitly reviewed model
extension. It must not bypass the normal-sheaf capacity guard or silently
change the existing sheaf layout. `SheafPool::release` re-zeroes the slot and
`free_empty_sheaf` may recursively return the charged sheaf-memory object;
oversize storage must preserve that release/charging path and barn membership
rather than becoming an unowned allocation.

## Refill output-buffer counterexample — safe API audit

`__refill_objects_node` writes `p[refilled]` while `refilled < max_objects`.
The pinned callers provide an output array with at least `max_objects`
entries, but the public Rust function also accepts an arbitrary slice. A
one-element `p` with `max_objects=2` on a partial slab with two free objects
makes the current implementation write the second object out of bounds. The
required fail-loud preflight is `OutputBufferTooSmall(p.len(), max_objects)`
after cache validation and before collection, preserving the partial list and
record pair. The current candidate implements that guard and
`refill_rejects_short_output_buffer`; the oversize prefill API remains a
separate missing unit. This is distinct from the oversize-sheaf case above:
the normal refill caller's buffer contract can be enforced directly without
redefining the pin's oversize replacement semantics.
