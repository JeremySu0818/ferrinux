# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Active: `smp` (`recheck`); other repairs open.

NPROC 8028/7881 DIFF-FAIL; SMP/RCU/scheduler, geometry, and metadata producers remain open. E820/SLUB/creation/standard-I/O matrices pass; failures retained.

Memblock `ff4b9466` and per-CPU calibration `269e7bb0` pass build/verify and
20/20 matrices. Do not synthesize reservation geometry. Evidence:
`nproc-node-identity-20270102/`.

HPET producer: real 73-byte memblock record + level-7 late initcall. Image
`9298ab6c` builds/verifies; focused tests and debug/release gates pass 2782.
Matched HPET probes, isolated flag256/flag4096 reproductions, and the clean
20/20 matrix pass. NPROC and whole-geometry differences stay open.
Evidence: `nproc-node-identity-20270102/hpet-resource-producer-20270102/`.

```sh
python3 tools/tests/context.py smp init/calibrate.c:253-318 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:5230-5245 rust/arch/x86/mm/tests/mm_cells.rs:11-12
```

Earlier: Git history/docs/evidence/; no closure claimed.
