# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is
`recheck`, blocking `workers`. Sheaf/IRQ and per-CPU fixes passed Q35 20/20.
NPROC remains DIFF-FAIL (reference 7881; Rust 8028–8030). Full per-CPU,
SMP/RCU/IRQ/workers/offline/flush, registry/pool/files/policy/VMA/dispatch, and
other live subsystems remain open.

Bounded CPU-time accounting is verified on image `0e58b9ae…`: debug/release
workspaces passed 2694/0 and final Q35 job `e97a5e1d…` passed 20/20. The earlier
16/20 SeaBIOS-only matrix failure is preserved. `getcpu` remains verified on
`ff361c64…`. CPU-time `clock_nanosleep`, full scheduler/timer producers,
`smp`/`dispatch`, and the remaining rewrite stay open. Evidence:
`docs/evidence/cpu-accounting-20270101/`, `docs/evidence/timekeeping/`, and
`docs/evidence/getcpu-20270101/`.

```sh
python3 tools/tests/context.py smp mm/slub.c:8864-8891 rust/mm/slub/src/init_chain.rs:311-347 rust/mm/percpu/src/dynamic.rs:149-210
```
CLI sends completions only. See docs/engineering/job-delivery.md.
