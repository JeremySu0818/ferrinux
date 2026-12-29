# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Reader unlock/AP startup (`38465afa`) and CPUHP BP/rollback (`580c8073`) are
committed with focused/workspace Miri, payload and QEMU evidence under
`docs/evidence/smp-locking/`; regular-boot metadata conditions remain skipped.

Miri `6eec72a6b67e`, `635d62f1f0a8`, and stopped `5d70c8320fbd` remain
failed/unverified; the full 149-test gate is open. The corrected
`cpu_started`/`beenonline` model passes host RCU 46/46 and workspace
2,059/2,059 in both profiles; focused Miri `aef31a7429c2` passed 7/7. Payload
verify and QEMU `0ffb6e04dafa` passed 20/20 (four metadata checks skipped).
Details: `docs/evidence/smp-locking/rcu-starting-model-20261229/`,
`docs/evidence/smp-locking/cpuhp-ap-20261229/`, and
`docs/evidence/smp-locking/qemu-ap-handoff-20261229/`.
Next: full Miri when memory permits. AP SLUB handoff and online GP snapshots
are implemented; offline RCU still needs dead capture/callback/barrier state (see
`docs/design/cpuhp-boot-state.md`).

Independent units pass host, workspace, payload, and QEMU gates. Per-CPU RCU
queues and the all-CPU SLUB barrier landed; offline migration and
`files` remain recheck (see `docs/design/`).

Open: general RCU concurrency and full initialization, real scheduler/IRQ/
migration/hotplug, concurrent poll/task-pool borrowing, non-pair readers,
worker prerequisites, and full split-phase AP/RCU online integration. Keep
`workers`, `offline`, and `flush` in recheck.

Historical pool Miri `6bd1d73721a5` lacks raw logs; its results/identity are
unverified and fresh pool Miri is open.

`ctor` is closed by formal differential at `b7c74cc5403e4d86b278b5d98ccdd9eed9ee647a` (`docs/evidence/ctor-scratch/verify-ctor-closure-20261229.log`).
Registry remains recheck: an 80-cache probe hits the 64-entry cap and needs
descriptor/per-cache creation rollback. Allocator/VMA recovery, public-bulk,
Maple Tree, live page-table/`VM_ACCOUNT`, and full SLUB SMP Miri remain open
(full-group admission is 13,312 MiB; focused targets passed). Regular
payload/QEMU metadata conditions remain skipped.

Blocked workers on smp <general RCU concurrency, full node-tree/workqueue init,
real scheduler/IRQ/migration/hotplug, non-pair readers, and Miri>. Full refill
fallback, non-pair reads, live scheduler/IRQ, workqueue/vmalloc/CPU-hotplug
producers, and full rollback remain open.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/smpboot.c:268-303 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:15284-15337 rust/kernel/rcu/tests/boot_concurrency.rs:82-176
```

Jobs: docs/engineering/job-delivery.md.
