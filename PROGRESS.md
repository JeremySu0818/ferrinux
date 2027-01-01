# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.
Sheaf lock order and IRQ nesting fixed. Workspace 2665, optimized SLUB 420, Q35 20/20. See `docs/evidence/smp-locking/sheaf-lock-review-20270101/`. See also `docs/evidence/smp-locking/console-review-20270101/` for the 38-commit review, printk handoff and UART fixes. Workspace 2675, Q35 20/20. Next check per-CPU area attachment.
Prior d43dd364… passed Q35 after two timeouts, per-CPU RO and hot-unplug probes and timeout/priority/CMSG/RCVPRIORITY differentials. Next per-CPU storage needs real task/stack producers and allocator/SMP support.
NPROC DIFF-FAIL/open (reference 7881; historical Rust 8028-8030; no fresh current-image value). Full per-CPU contents/new chunks/registry storage, SMP/RCU/IRQ/workers/offline/flush, exact warning rendering, non-COM1 readback, and hotplug reinsertion remain open. GP/loglevel, TSS/GP/sharing/lockdown/cred_jar/auxv, signal/core-dump/VMA/calibration/audit, early loglevel, console MMIO/readback, and Krealloc/pool live behavior.
Evidence: `docs/evidence/smp-locking/percpu-ro-after-init-20270101/`.
```sh
python3 tools/tests/context.py smp include/linux/local_lock_internal.h:145-203 rust/mm/slub/src/shared.rs:247-287 rust/mm/slub/tests/defer_tests.rs:1305-1346
```
CLI sends completions only. See docs/engineering/job-delivery.md.
