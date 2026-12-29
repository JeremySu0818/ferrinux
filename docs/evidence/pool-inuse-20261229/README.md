# Backed pool inuse record repair

The pre-fix regression `pool_record_inuse_tracks_alloc_and_free` failed because
`BackedObjectPool::alloc` changed only the local counter while the authoritative
slab record stayed at zero. `before.log.gz` preserves that result. The repair
validates local/record agreement before mutation, commits the record transition,
and restores both representations on failed writes. `after.log.gz` and the
compressed SLUB debug/release logs record the passing regression and suites.

The new `PoolInuseMismatch` error makes a divergent fixture fail before mutation;
the regression also checks failed-write rollback and mismatch preservation.
Backed VMA and file-table suites pass in debug and release. The full staged
workspace log is under
`../smp-locking/rcu-slab-overflow-20261228/smp-boot-rcu-init-20261229/`.

This does not close the pool row: whole-slab release policy, consumer-side
failure injection, multi-slab growth, cache flags, and stale-handle consumers
remain subject to the original pool/files gates. General SMP and registry
closures are separate and remain open.

The follow-up record-pair regression also checks the authoritative freelist
head after allocation, free, and failed-write rollback. Its focused SLUB,
backed VMA, and file-table suites pass in debug and release, and the staged
full debug workspace passes 2,046 tests in 356 clean result blocks. A fresh
full release-workspace run and pair-focused Miri verification remain open.
Job `6bd1d73721a5` was launched at `c3186f0a12` before the pair edits and is
interrupted. Its runner log and the raw log directory
`/tmp/opencode/miri-pool-inuse-20261229-c3186f0a/` are absent, so its five test
results and input identity cannot be reviewed or ACKed. It provides no pair
verification; fresh pool Miri remains open.
