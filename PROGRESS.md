# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.

**Active ID `workers`** is the direct unresolved prerequisite of `flush`.
The queued SLUB flush driver and paused-queue differential are committed at
`c108c25556df36fffb760e878a971542abf660f1`; the formal 25-scenario verifier
passed at that revision. The deferred-vfree stride/provenance correction is
committed at `9b9182efc67ad28f22174e053c3639e3c77b56a1`, whose committed
workqueue verifier also passed. `flush`, `offline`, and `workers` remain
`recheck`.

Blocked flush on workers <real delayed_vfree_work dispatch through mapped
per-CPU storage and completion before teardown>

The bound-state regression now covers queued execution/completion through
mapped per-CPU storage, and the payload uses the real delayed-vfree handler.
The binding now uses base-plus-unit-stride with whole-allocation provenance;
the padded-stride regression passes normal, release, and Miri checks. The
stride-corrected `workers-stride2-20261226a` matrix passed **20/20** with all
boots reaching the model. The final whole-allocation-bind
`workers-final-20261226a` matrix also passed **20/20** with all boots reaching
the model (image SHA-256 `6d7628991139a4831d55675ffe7bf001407a27f17d2a778a4dc20b392c992809`).
The committed verifier log is `docs/evidence/workers-bound/verify-workers.log`.
Do not queue vfree during the silent pre-scheduler boot window.
A real system workqueue owner and a live deferred-free caller remain open, as
are the area-table model bound and real SMP scheduling. The evidence-only
commit `7bb6b36` records the successful committed verifier. Next: inspect and
implement the `offline` CPUHP lifecycle dispatch prerequisite without closing
`workers` from serialized fixtures. No push, publication, or deployment.

```sh
python3 tools/tests/context.py workers mm/vmalloc.c:3408-3439 rust/mm/vmalloc/src/vfree.rs:187-270 rust/mm/vmalloc/tests/vfree_tests.rs:248-275
```
