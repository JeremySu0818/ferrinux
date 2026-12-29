# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.
**Active ID `smp`** blocks `workers` and stays **recheck**; node-refill
fallback and stale-pair regression are landed.

Audit repairs based on 6cd8043e cover SLUB RCU poll admission and retry,
ordered page references, backed pool constructors and stale head rejection,
fixed VMA replacement capacity, and MADV_REMOVE through VFS. See
`docs/evidence/mm-audit-20261229/README.md`; that earlier debug/release run
passed 2,051 and its QEMU matrix passed 20/20. The VMA oracle matches 35 cases
and the isolated MADV_REMOVE probe matches 144.
SMP keeps the caller/GP split, CPU projection, migration guards, serialized
direct-AP RCU startup and boot-time guard waits. The reader-unlock/AP-startup
candidate adds joint retrying GP/per-CPU acquisition and need-QS and blocked-
reader regressions. Its debug and release workspaces each pass 2,053; affected
release passes 393; focused Miri job `a6566cc8199e` passed 2/2 and was ACKed
after live/staged input hashes matched. The pinned four-corpus differential,
payload build and `xtask verify` pass. Evidence:
`docs/evidence/smp-locking/rcu-slab-overflow-20261228/smp-reader-unlock-20261229/README.md`.
QEMU matrix job `4bb0a3392e95` passed 20/20 `DIFF-PASS` with no retries and was
ACKed after raw-log and image-hash review; regular-boot metadata conditions
remain skipped.
General RCU concurrency, full initialization, real scheduler/IRQ/migration/
hotplug, concurrent poll/task-pool borrowing, non-pair readers, live hotplug
and the worker prerequisites remain open. Retest those next.

Job `6bd1d73721a5` is historical pool Miri on c3186f0a12, before the pair
and audit changes. Inspect its five tests and save logs before ACK. Fresh
Miri on the repaired inputs remains open. Historical job output lives in
`/tmp/opencode/miri-pool-inuse-20261229-c3186f0a/`.

`ctor` is closed by formal differential at `b7c74cc5403e4d86b278b5d98ccdd9eed9ee647a`
(`docs/evidence/ctor-scratch/verify-ctor-closure-20261229.log`). Registry remains
recheck: 80-cache probe hits the 64-entry cap; see `docs/design/registry-dynamic-storage.md`.
Registry review requires descriptor/per-cache creation rollback.
Allocator/VMA recovery, public-bulk, and Maple Tree remain open. Full SLUB SMP
Miri is admission-blocked (13,312 MiB default); focused RCU
and four SLUB SMP targets passed 1/1 and 9/9 with one worker (2,048/4,096 MiB).
Live page-table/`VM_ACCOUNT` verification remains open. Regular payload/QEMU
meta conditions remain skipped. Handoff: `python3 tools/tests/local_paths.py handoff`.

Blocked workers on smp <general RCU concurrency, full node-tree/workqueue init,
real scheduler/IRQ/migration/hotplug, non-pair readers, and Miri>. Full refill
fallback, non-pair reads, and live scheduler/IRQ remain open. Keep `workers`,
`offline` and `flush` in recheck. Live workqueue, vmalloc, CPU-hotplug producers
and full rollback remain open.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/smpboot.c:268-303 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:15238-15295 rust/kernel/rcu/tests/boot_concurrency.rs:6-76
```

Jobs: docs/engineering/job-delivery.md.
