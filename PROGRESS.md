# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is
`recheck`, blocking `workers`. Sheaf/IRQ and per-CPU attachment fixes passed
Q35 20/20; see `docs/evidence/smp-locking/`. NPROC remains DIFF-FAIL (reference
7881; historical Rust 8028–8030). Full per-CPU, SMP/RCU/IRQ/workers/offline/
flush, registry/pool/files/policy/VMA/dispatch, and other live subsystems remain
open.

Timekeeping conversion and `clock_nanosleep`/`clock_gettime`/`clock_getres`
paths verified on image `4ebd8b2b…` (workspace 2690/0, Q35 20/20).
`getcpu` also passed 20/20 on image `ff361c64…`; earlier failures are preserved.
Real task CPU-time/timer producers and `smp`/`dispatch` remain open.
Evidence: `docs/evidence/timekeeping/` and `docs/evidence/getcpu-20270101/`.

```sh
python3 tools/tests/context.py smp mm/slub.c:8864-8891 rust/mm/slub/src/init_chain.rs:311-347 rust/mm/percpu/src/dynamic.rs:149-210
```
CLI sends completions only. See docs/engineering/job-delivery.md.
