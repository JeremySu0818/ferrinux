# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Active: `smp` (`recheck`); other repairs open.

NPROC 8028/7881 DIFF-FAIL; SMP/RCU/scheduler, geometry, and metadata producers remain open.

HPET producer `9298ab6c` and earlier memblock/calibration milestones retain their passing matrices and evidence under `nproc-node-identity-20270102/`.

Audit repairs direct-map options/leaves/tails and POSIX timer allocation and expiry. Workspace 2800 and Q35 20/20 pass. Evidence: `docs/evidence/smp-locking/{direct-map,posix-timer}-parity/`. KASLR and live post-bootmem callers remain open.

```sh
python3 tools/tests/context.py smp init/calibrate.c:253-318 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:5230-5245 rust/arch/x86/mm/tests/mm_cells.rs:11-12
```

Earlier: Git history/docs/evidence/; no closure claimed.
