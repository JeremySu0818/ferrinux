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

## Wrong-owner unlock follow-up

A focused audit found that `SharedSheafLockGuard::unlock` cleared `active` and
decremented preemption even when `unlock_shared` failed. New wrong-owner and
unwind regressions reproduced the resulting owner/depth mismatch. The guard now
releases preemption only after a successful owner unlock; `Drop` retries the
owner unlock and releases preemption only on success, leaving both intact for
explicit recovery after a persistent failure. Both production call sites
propagate the error. Focused debug/release tests pass 3/3, full SLUB debug and
release suites pass 410/410 each, and debug workspace job `e0677dae2d1d` passed
2,628 tests; release workspace job `96093a772e01` also passed 2,628 tests.
The corrected payload builds and verifies as image `3cb55923…`; Q35 matrix job
`15f68e55e514` passed **20/20 DIFF-PASS** with all boots on attempt 1. Payload
target check passes with the same eight warnings; release Clippy retains the
pre-existing `main.rs:41618` error. Evidence:
`docs/evidence/smp-locking/shared-lock-unlock-20270101/`.

## Evidence and remaining gates

See `docs/evidence/smp-locking/rcu-slab-overflow-20261228/shared-lock-20261228/README.md`
for the before/after logs. The exact focused test, all 43 `defer_tests`, all
three `smp_partial_collection` tests, native debug/release SLUB suites, repeated
native race runs, Clippy, formatting, and the 1,936-test lock-only workspace gate
pass on the repaired input.

Still open:

1. Cover every affected consumer with the final native SLUB suite.
2. Audit every whole-state and field-split unsafe projection under the new lock,
   including unwinding and nested guard order. Preserve the documented unsafe
   invariants and add compile-fail coverage where safe callers could violate them.
3. Real SMP scheduling, IRQ interleaving, CPU migration/hotplug, and direct
   pinned-C differential execution remain unverified. Serialized fixtures do not close those gates.
4. The separate VMA, pool, `krealloc`, public-bulk remainder, and prefill/Maple
   Tree obligations remain open independently of this lock repair.
