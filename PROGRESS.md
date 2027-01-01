# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Active: `smp` (`recheck`); other repairs open.

NPROC 8028/7881 DIFF-FAIL; SMP/RCU/scheduler, reservation geometry, and metadata producers remain open.

28-commit audit (`85863969..9906125c`) complete across direct-map (options/leaves/RO aliases/1 GiB base/PAT), time/syscalls (timers, O(1) ns, zero-len copy, sigevent, nanosleep), CPU accounting, SLUB entry/CpuLock, ACPI physical-node/LNXVIDEO, and resource/PCI bounds. Final image `cd89ef67`: debug/release workspaces 2,811/0, Q35 matrix 20/20 attempt 1. Evidence: `docs/evidence/smp-locking/`.

```sh
python3 tools/tests/context.py smp init/calibrate.c:253-318 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:5230-5245 rust/arch/x86/mm/tests/mm_cells.rs:11-12
```

Earlier: Git history/docs/evidence/; no closure claimed.
