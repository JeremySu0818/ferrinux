# SharedSlub lock ownership and Miri recovery

Status: partially addressed; `smp` remains **recheck**. The custom Rust rwlock
is not a Linux ABI operation, but its unsafe state/model projections must preserve
the allocator's ownership and concurrency contracts.

## Failure and correction

The previous separate reader/writer/pending flags allowed a reader to admit
while a writer published. Miri `0be734f1ad96` then reported a whole-state retag
racing an atomic sheaf-owner unlock in `SharedSlub::kmem_cache_free_on_cpu`
(`rust/mm/slub/src/shared.rs:447`). The focused
`shared_slow_free_and_fast_allocation_preserve_ownership` test reproduced both
the Stacked Borrows violation and a data race. The full group passed 149 tests
in other targets but did not reach three deferred tests.

`SharedLock` now uses one `AtomicUsize` state. Reader admission CASes the exact
state, writer election sets a pending bit to stop new readers, and writer
publication changes pending to writer only after the reader count reaches zero.
The fast path remains concurrent; it is not replaced by a global mutex.

## Evidence and remaining gates

See `docs/evidence/smp-locking/rcu-slab-overflow-20261228/shared-lock-20261228/README.md`
for the before/after logs. The exact focused test, all 43 `defer_tests`, all
three `smp_partial_collection` tests, native debug/release SLUB suites, repeated
native race runs, Clippy, formatting, and the 1,936-test lock-only workspace gate
pass on the repaired input.

Still open:

1. The two `SharedSlub` cases in `sheaf_tests` now pass 2/2, but a complete
   final SLUB Miri group must still pass on the final staged revision; earlier
   passes do not cover every consumer or revision.
2. Audit every whole-state and field-split unsafe projection under the new lock,
   including unwinding and nested guard order. Preserve the documented unsafe
   invariants and add compile-fail coverage where safe callers could violate them.
3. Real SMP scheduling, IRQ interleaving, CPU migration/hotplug, and direct
   pinned-C differential execution remain unverified. Serialized fixtures and
   Miri do not close those gates.
4. The separate VMA, pool, `krealloc`, public-bulk remainder, and prefill/Maple
   Tree obligations remain open independently of this lock repair.
