# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is
`recheck`, blocking `workers`. Sheaf/IRQ and per-CPU attachment fixes passed
Q35 20/20; see `docs/evidence/smp-locking/`. NPROC remains DIFF-FAIL (reference
7881; historical Rust 8028–8030). Full per-CPU, SMP/RCU/IRQ/workers/offline/
flush, registry/pool/files/policy/VMA/dispatch, and other live subsystems remain
open.

Timekeeping conversion repair verified: focused 17/17 debug+release, workspace
2685/0 in both profiles, payload verify, and Q35 20/20 on image `d0a672…`.
Evidence: `docs/evidence/timekeeping/timespec-conversion-20270101/`.
Next bounded syscall: `clock_nanosleep` (230) is still `-ENOSYS` on Rust versus
`0` on the pin; implement validation and live sleep paths with matched probes.
Keep `smp`/`dispatch` open.

```sh
python3 tools/tests/context.py smp mm/slub.c:8864-8891 rust/mm/slub/src/init_chain.rs:311-347 rust/mm/percpu/src/dynamic.rs:149-210
```
CLI sends completions only. See docs/engineering/job-delivery.md.
