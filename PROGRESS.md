# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; `smp` is `recheck`, blocking `workers`.
Active `percpu-ro-after-init-20270101`: image `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`; debug `6648c74539fd` and actual release `3889de8815e2` each passed 2,664 tests. Live array PTE is RW=0 after `mark_readonly`; array/hot-unplug probes pass. Q35 attempts `f182c676fbdd` (19/20, `reg4096` timeout) and `2b2dad8e4a45` (16/20, `flag512` timeout) failed; focused controls pass. Final Q35 `27d57edcfcb3` passed 20/20 with every boot on attempt 1; committed locally as `ced46eb10d103a1872eb672d265b20537d4f921a`. Timeout differential passes; next per-CPU storage is blocked on real task/stack producers and allocator/SMP support; gates remain open.
NPROC DIFF-FAIL/open (reference 7881; historical Rust 8028-8030; no fresh current-image value). Full per-CPU contents/new chunks/registry storage, SMP/RCU/IRQ/workers/offline/flush, exact warning rendering, non-COM1 readback, and hotplug reinsertion remain open. Other partial gates include GP/loglevel, TSS/GP/sharing/lockdown/cred_jar/auxv, signal/core-dump/VMA/calibration/audit, early loglevel, console MMIO/readback, and Krealloc/pool live behavior.
Evidence: `docs/evidence/smp-locking/percpu-ro-after-init-20270101/`.
```sh
python3 tools/tests/context.py smp include/linux/local_lock_internal.h:145-203 rust/mm/slub/src/shared.rs:247-287 rust/mm/slub/tests/defer_tests.rs:1305-1346
```
Job docs/engineering/job-delivery.md.
