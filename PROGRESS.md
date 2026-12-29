# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Reader unlock/AP startup landed in `38465afa`: both workspace profiles pass
2,053, focused Miri passes 2/2, the four pinned RCU corpora match, and QEMU
passes 20/20. Evidence: `docs/evidence/smp-locking/rcu-slab-overflow-20261228/smp-reader-unlock-20261229/README.md`; earlier MM audit: `docs/evidence/mm-audit-20261229/README.md`.
The BP up-callback/offline-rollback unit adds shared increasing-state walking:
SLUB passes 340 per
profile and the workspace passes 2,058. Offline rollback now stops at partial
state 11 (the pre-fix result was 235). Final two-target Miri job `85d1d04e30cf` passed 31/31 and was ACKed. The final
payload build and `xtask verify` pass; final matrix job `7f0dc9594984` passed
20/20 and was ACKed. Regular-boot metadata conditions remain skipped. Evidence:
`docs/evidence/smp-locking/cpuhp-up-20261229/README.md`.

Miri job `6eec72a6b67e` failed (-15); no full-group result is claimed.
Live candidate is staged; workspace debug/release pass 2,058.
Next: final staged review and local commit; fresh Miri remains unverified.

Open: general RCU concurrency and full initialization, real scheduler/IRQ/
migration/hotplug, concurrent poll/task-pool borrowing, non-pair readers,
worker prerequisites, and full split-phase AP/RCU online integration. Keep
`workers`, `offline`, and `flush` in recheck.

Historical pool Miri `6bd1d73721a5` (c3186f0a) is interrupted; its recorded
raw logs are missing. Inspect all five tests, logs, and input identity before
ACK; fresh pool Miri remains open.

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
python3 tools/tests/context.py smp arch/x86/kernel/smpboot.c:268-303 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:15238-15295 rust/kernel/rcu/tests/boot_concurrency.rs:6-76
```

Jobs: docs/engineering/job-delivery.md.
