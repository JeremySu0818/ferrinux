# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Active: `smp` (`recheck`); SLUB `97ad55df`, E820 `2d870ff8`; other repairs open.

E820/SLUB/creation/standard-I/O matrices pass; failures retained.
NPROC 8028/7881 DIFF-FAIL; SMP/RCU/scheduler open.

Memblock node identity/reserve-end `ff4b9466` passes build/verify and matrix
20/20. The low reference reservation is `reserve_real_mode`'s blob; Rust's
trampoline uses one page. Do not tune reference geometry.

Per-CPU calibration has distinct embedded `cpu_loops_per_jiffy` and `CpuInfo`
producers. Image `269e7bb0` builds/verifies; debug/release gates pass 2778
tests and AP3/RCU probes pass. Matrix 20/20 passes;
geometry remains 37/39. Next: initial page-table/metadata producers, no tuning.
Evidence: `nproc-node-identity-20270102/cpu-info/`.

```sh
python3 tools/tests/context.py smp init/calibrate.c:253-318 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:5230-5245 rust/arch/x86/mm/tests/mm_cells.rs:11-12
```

Earlier: Git history/docs/evidence/; no closure claimed.
