# Main-batch post-commit partial-free ownership

Status: partially addressed. Commit-aware remainder tracking is implemented in
the main batch, but the additional failure-injection cases below remain open.

## Counterexample and current boundary

A scratch batch containing one object from slab A, three objects from slab B,
and one invalid address first allowed slab A's group to commit before the
invalid group failed. The old main-batch path returned `SlabNotFound` with
`main.size = 0`, losing the four uncommitted objects (the invalid address and
three B objects). The raw failure is
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/main-flush-partial-before.log.gz`.

The new `validate_bulk_objects` preflight rejects invalid addresses before any
size reduction or group commit. `main_flush_rejects_invalid_object_before_commit`
verifies that A and B retain their original inuse counts and that the main
sheaf retains all five objects and its original size. This does not provide
rollback for an error after a group has already committed.

## Reproduced post-commit failure

A second scratch fixture uses valid addresses from slabs A and B, sets B's
`inuse` to zero before the second group, and orders the batch as `[B, A]`.
The first A group commits; the B group then fails with
`InuseUnderflow(0, 1)`. The old main-batch path leaves `main.size = 0` instead
of retaining B's object (`main-flush-post-commit-before.log.gz`).
`main-flush-post-commit-repro.patch` preserves the fixture. The live
implementation now tracks the uncommitted remainder and whether the freelist
CAS committed, and restores only uncommitted objects on error.
`main_flush_post_commit_error_preserves_remainder` verifies that A stays freed
while B's object is restored with `main.size = 1`; `remainder-live-native.log.gz`
records the affected debug/release runs. The invalid-address preflight and this
post-commit regression are separate. The remaining failure-injection cases are
not closed by that single regression.

## Required acceptance cases

Inject a failure after the first group commits, including list corruption,
RCU/allocation failure, and unlock failure. Track retained, transferred, and
released object identities at each exit. The main sheaf must retain every
uncommitted object exactly once, earlier committed groups must remain freed,
and retry must not double-free or lose objects. Verify lock and IRQ restoration
and eventual progress after correcting the injected failure.

The post-CAS list-corruption case is covered by the live
`main_flush_post_cas_list_error_preserves_commit` regression. B is removed from
the partial list but left marked partial, so the second group fails after its
freelist CAS and is not restored; the earlier committed A group stays freed.
The original scratch repro is preserved in `main-flush-post-cas-list-repro.patch`
and `main-flush-post-cas-list.log.gz`, and the promoted run is recorded in
`sheaf-post-cas-live-20261228.log.gz`. The earlier RCU-overflow expectation was
corrected because a full inline queue extends a slab-owned continuation instead
of returning `RcuQueueOverflow`.

The multi-batch prefix and original-order cases are covered by
`main_flush_error_preserves_prefix_and_remainder` and
`main_flush_error_preserves_original_order`. Their failing scratch traces are
`main-flush-prefix-before.log.gz` and `main-flush-order-before.log.gz`; the
combined patch is `main-flush-prefix-order-repro.patch.gz`, and the passing live
run is `main-flush-prefix-order-live.log.gz`. The restoration helper preserves
the untouched prefix and matches uncommitted identities with multiplicity so
compaction swaps cannot reorder them.

The sibling `sheaf_flush_unused` post-CAS case is covered by
`sheaf_flush_unused_post_cas_error_preserves_commit`; its pre-CAS control is
`sheaf_flush_unused_error_preserves_remainder`. The failing trace and correction
are `sheaf-flush-unused-post-cas-before.log.gz` and
`sheaf-flush-unused-post-cas-repro.patch.gz`; the passing run, including
re-linking B and retrying without a second free, is
`sheaf-flush-unused-retry-live.log.gz`. Both flush families now share the same
original-order restoration helper and remainder-aware bulk operation. The
unused-sheaf repair/retry case is covered.

Invalid-address preflight is covered by
`sheaf_flush_unused_rejects_invalid_object_before_commit` and
`kmem_cache_free_bulk_rejects_invalid_object_before_commit`, in addition to the
existing main-batch regression. The failing traces and correction are
`sheaf-flush-unused-invalid-before.log.gz`, `public-bulk-invalid-before.log.gz`,
and `bulk-preflight-repro.patch.gz`; the passing run is
`bulk-preflight-live.log.gz`. Main-batch unlock-failure injection and repair/retry are covered by
`main_flush_unlock_failure_preserves_batch_and_retry`; its failing/passing traces
and correction are under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/main-unlock-20261228/`.
Other main-batch retry cases remain open. The RCU source audit also rules out queue-full as a
`RcuQueueOverflow` injector for slab deferral: `RcuQueue::defer_slab` extends
the slab-owned continuation when the inline queue is full. Continuation
allocation failure injection and the remaining post-commit cases stay open.

Deferred continuation metadata prevalidation is now covered by
`deferred_continuation_error_preserves_new_slab_links`: the failing trace shows
the new slab's links being overwritten before the error, while the fixed trace
shows them unchanged. The correction and raw evidence are
`deferred-continuation-prevalidation.patch.gz`,
`deferred-continuation-links-before.log.gz`,
`deferred-continuation-links-after.log.gz`, and
`deferred-continuation-prevalidation-20261228-summary.txt`.

Post-`dec_slabs` continuation preflight now covers both `__slab_free_with_commit`
and `__kmem_cache_do_shrink`. `discard_typesafe_defer_error_preserves_uncommitted_last_free`
and `shrink_defer_error_preserves_partial_surgery` retain the failing traces,
verify unchanged ownership after the error, and repair/retry/drain exactly once.
Evidence is under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/post-dec-deferred-preflight-20261228/`.
The zone/order preflight now covers immediate non-RCU `__free_slab`, deferred
enqueue/callback, and shrink, with last-free and shrink repair/retry and block
reuse. List/post-prepare and later charged-free/PCS failures remain open;
alignment/range and PCP capacity are covered by the live candidate and its
native/debug-workspace evidence. RCU continuation promotion recovery also has
live native/debug-workspace evidence; other deferred RCU failure legs remain
open. Barn invalid-object and charged-lookup preflight is also covered; it does
not close all barn failure recovery. Evidence is under
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/`
and `docs/evidence/smp-locking/rcu-slab-overflow-20261228/combined-preflight-20261228/`.
Public `kmem_cache_free_bulk` and the PCS slow-path fallback still use the
non-remainder bulk loop; post-builder error recovery and its input-order/ownership
contract remain an open case. The disposable probe
`public-bulk-compaction-probe.log.gz` shows committed A identities left in `p`
after a later pre-CAS B error; its patch and raw trace are in the focused
evidence directory. Upstream returns `void` and supplies no remaining count;
the Rust error/retry contract must be resolved before changing this path. No
public retry contract or ABI was changed.

Source recheck of `build_detached_freelist` (`mm/slub.c:7248-7305`) shows that
it compacts unprocessed identities into the prefix and returns `same` internally.
That preserves information for an internal caller, but public
`kmem_cache_free_bulk` still returns `void` and exposes neither the count nor a
remaining slice. Tracking a count only inside Rust therefore does not define the
public retry identity set; the contract remains open rather than being solved by
an ABI change or by guessing which compacted entries are committed.

The public entry now also validates every existing slab-owned RCU continuation
before the first group commits. `public_bulk_invalid_continuation_preserves_all_ownership`
covers the former compaction trace and verifies the original `p`, slab inuse counts,
slab count, and RCU pending count are unchanged. This is not a general rollback for
later post-builder errors. The internal bulk and remainder-aware flush entries now
use the same preflight; other direct recovery paths still need review.
`free_to_pcs_bulk` also validates complete per-slab input counts before
partitioning, so an underflow is rejected before an earlier PCS batch can commit.
Other later errors and objects already transferred before those failures remain
open. The non-sheaf public loop now applies the same complete per-slab count
check before its first detached group, covering the corresponding earlier-group
underflow without changing the API.

The sibling bulk-allocation caller now has a live fast-prefix error cleanup:
`bulk_alloc_slow_error_still_frees_fast_path_object` injects a corrupt partial-list
link after one PCS object has been taken. The pre-fix trace leaves slab 921 at
`inuse=2`, freelist head `2`; the fixed caller returns that object to the slab
(`inuse=1`, head `0`) before propagating the original error; repair plus retry
returns exactly slab 922 indices 1 and 2 without reusing it. This does not change
the public-free remainder issue
above. A refill-only preflight now rejects malformed free chains before collection
or detach; `bulk_refill_rejects_bad_freelist_before_detach` verifies the same error
with the original slab and output buffer unchanged. Other slow-refill errors that
occur after output still need count-aware cleanup; no new remaining-count ABI was
introduced.
