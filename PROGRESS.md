# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is
`recheck`, blocking `workers`. Sheaf/IRQ and per-CPU fixes passed Q35 20/20.
NPROC remains DIFF-FAIL (reference 7881; Rust 8028–8030). Full per-CPU,
SMP/RCU/IRQ/workers/offline/flush, registry/pool/files/policy/VMA/dispatch, and
other live subsystems remain open.

`current`/fw part: `25484606…`/`4e34b2d9…`; 2716/0; Q35 passed; NPROC open.
NPROC 8028!=7881; SMP open.
Evidence: `docs/evidence/task-reentrant-accounting-20270101/`.

Signal-mask unit verified: image `89dbdfea…` verifies; fresh probe target
fields match, debug/release exercises passed 2707/0, and final Q35 job
`6f7348bf2c46` passed 20/20. Earlier failed attempts are preserved. Shared/
process pending signals, normal producers, scheduler/SMP, and NPROC remain open.
Evidence: `docs/evidence/signal-masks-20270101/`.

```sh
python3 tools/tests/context.py smp mm/slub.c:8864-8891 rust/mm/slub/src/init_chain.rs:311-347 rust/mm/percpu/src/dynamic.rs:149-210
```
CLI sends completions only. See docs/engineering/job-delivery.md.
