# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.

**Active ID `workers`** remains the direct unresolved prerequisite of `flush`.
The queued SLUB flush driver and paused-queue differential are committed at
`c108c25556df36fffb760e878a971542abf660f1`; the formal 25-scenario verifier
passed at that revision. The deferred-vfree stride/provenance correction is
committed at `9b9182efc67ad28f22174e053c3639e3c77b56a1`, whose committed
workqueue verifier also passed. `flush`, `offline`, and `workers` remain
`recheck`.

Blocked flush on workers <real delayed_vfree_work dispatch through mapped
per-CPU storage and completion before teardown>

The bound-state regression covers queued execution/completion through mapped
per-CPU storage, and the payload uses the real delayed-vfree handler. The
binding uses base-plus-unit-stride with whole-allocation provenance; normal,
release, and Miri regressions pass. The final `workers-final-20261226a`
matrix passed **20/20** with all boots reaching the model (image SHA-256
`6d7628991139a4831d55675ffe7bf001407a27f17d2a778a4dc20b392c992809`).
A real system workqueue owner and a live deferred-free caller remain open, as
are the area-table model bound and real SMP scheduling. Do not queue vfree
during the silent pre-scheduler boot window.

Commit `777018d498ac3e2df15b19463dd2074ddc78b3ab` preserves the deferred-vfree
scheduling-failure chain and uses wrapper-local retry state instead of dropping
the first area.  The new
recovery and same-address regressions pass, as do the full workspace,
release, Miri, payload verification, and the `workers-recovery-20261226a`
QEMU 11.1.4 matrix (**20/20**, image SHA-256
`e7cec4c3246bc570fdd5be186196d74685e281f7a7388ffedffa632a4558e252`).
The real system workqueue owner and live vmalloc producer/caller remain open.

Additional offline recheck (not an active-ID transition): the fixed-state
CPUHP registry and serialized dispatcher are implemented in
`rust/mm/slub/src/cpuhp.rs`; raw `slub_cpu_dead` no longer owns the online
mask. Registration, callback-visible state, rollback, retry, and failure
retention have focused regressions. The C-core/Rust oracle, six-scenario
offline differential, all 25 reclaim scenarios, workspace/release tests,
Miri checks, payload verification, and the `offline-cpuhp-20261226b` QEMU
11.1.4 matrix (**20/20**, image SHA-256
`947e20ce1606f50397e8db6e8aa84bb92d94158be6241c362ffb73f3ae488128`)
pass. These are partial results, not `offline` closure. The live payload
CPU-hotplug caller, full architecture rollback/online-mask restoration, and
matching C-oracle SLUB drain failure remain open.

```sh
python3 tools/tests/context.py workers mm/vmalloc.c:3408-3439 rust/mm/vmalloc/src/vfree.rs:187-270 rust/mm/vmalloc/tests/vfree_tests.rs:248-275
```

No push, publication, or deployment.
