# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**. The shared
node-refill path now has a production optimistic-return/remainder-fallback
operation and a stale-pair regression with a no-conflict control.

Local partial commit `c60bd57d7805502bf263fb99f3937e2b5496815d` preserves this
verified unit with the enabled hook. Full native crate, release workspace,
current Miri, payload, and QEMU gates remain open.

The working candidate includes fixed-buffer flush validation and trylock-first
error cleanup; see `docs/evidence/smp-locking/rcu-slab-overflow-20261228/`.
Failed workspace job `55b5a9394f50` exposed an incorrect capacity guard; it was
removed after RCU tests passed 13/13. Fresh trylock-first workspace job
`ac7377cf2a30` passed 1,902 tests with an exact staged-input match. Current
affected targets pass `sheaf_tests` 38/38, `free_tests` 23/23, and RCU 13/13 in
debug and release; the final flush, wrapper, and contention regressions also
pass, with formatting, Clippy, and 41 repository tests. Older Miri job
`1331f1ee2a9b` remains in `sheaf_tests`; the full native crate is deferred until
memory is safe. Release workspace, full current SLUB Miri plus `free_tests`,
payload, and QEMU remain required. The oversize-prefill representation remains
open in the registered obligations. `smp` stays recheck; QEMU remains 11.1.4.

Blocked workers on smp <real SMP scheduling, IRQ interleaving, non-pair record
readers, live sheaf scheduler callers, and CPU-hotplug execution>

Full refill fallback, non-pair reads, and live scheduler/IRQ remain open;
`smp` stays recheck until real execution is verified.

Keep `workers`, `offline` and `flush` in recheck. Live system workqueue,
vmalloc and CPU-hotplug producers and full rollback remain open.

```sh
python3 tools/tests/context.py smp mm/slub.c:7361-7430 rust/mm/slub/src/sheaf.rs:1828-1910 rust/mm/slub/tests/smp_partial_collection.rs:433-536
```

Keep future work local unless separately authorized.
