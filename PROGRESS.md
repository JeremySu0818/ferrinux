# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.

**Active ID `workers`** is the direct unresolved prerequisite of `flush`.
The queued SLUB flush driver and paused-queue differential are committed at
`c108c25556df36fffb760e878a971542abf660f1`; the formal 25-scenario verifier
passed at that revision, and the final `flush-queue-20261226c` QEMU 11.1.4
matrix passed 20/20. `flush`, `offline`, and `workers` remain `recheck`.

Blocked flush on workers <real delayed_vfree_work dispatch through mapped
per-CPU storage and completion before teardown>

The bound-state regression now covers queued execution/completion through
mapped per-CPU storage, and the payload uses the real delayed-vfree handler.
The binding now uses base-plus-unit-stride with whole-allocation provenance;
the padded-stride regression passes normal, release, and Miri checks. The
stride-corrected `workers-stride2-20261226a` matrix passed **20/20** with all
boots reaching the model. The final whole-allocation-bind
`workers-final-20261226a` matrix also passed **20/20** with all boots reaching
the model. Do not queue vfree during the silent pre-scheduler boot window.
A real system workqueue owner and a live deferred-free caller remain open, as
are the area-table model bound and real SMP scheduling. Do not claim closure
from serialized fixtures. No push, publication, or deployment.

```sh
python3 tools/tests/context.py workers mm/vmalloc.c:3408-3439 rust/mm/vmalloc/src/vfree.rs:187-270 rust/mm/vmalloc/tests/vfree_tests.rs:248-275
```
