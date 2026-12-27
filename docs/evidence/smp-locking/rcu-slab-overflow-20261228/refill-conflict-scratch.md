# Scratch-only shared refill conflict experiment

This is a disposable model experiment, not production code, a production test
hook, or live SMP evidence. The scratch archive used the node-refill candidate
(Rust snapshot `eedd8a6b33da`) and added a one-shot CAS conflict immediately
after detach, plus a valid concurrent free of allocated object 0.

The normal shared node-refill run copied object 1, took the optimistic-conflict
fallback, and preserved `inuse=1`, off-partial ownership, and the freelist chain
`2 -> ... -> 63 -> 0 -> NULL`. Node-list and IRQ/preemption state were restored.
The pass log is `refill-conflict-pass.log.gz`.

Replacing the fallback `__slab_free` with `Ok(())` made the same test fail with
`inuse=63` instead of `1`; see `refill-conflict-mutant.log.gz`. The scratch
patches are `refill-conflict-sheaf.patch`, `refill-conflict-slabmem.patch`,
`refill-conflict-shared.patch`, and `refill-conflict-test.patch`.

A real thread-interleaving regression and a direct pinned-C differential remain
open. This scratch result does not close them.
