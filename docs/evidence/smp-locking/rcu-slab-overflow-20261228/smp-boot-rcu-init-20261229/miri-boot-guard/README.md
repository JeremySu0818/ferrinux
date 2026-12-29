# Boot-time RCU guard waiting — focused Miri evidence

Job `2f29ebaffc61` ran at Ferrinux HEAD
`4cbd5f868aa8d02eb43bbdd132c207e3661eb557` with staged snapshot
`92cd2fa39f1c065286a71a01a09c8d793df7fc527de3ed4ca1f3737084f43ae2`;
`matches_index` is true. The pinned Linux reference is
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The job used one worker and the documented small-target host budget
(`FERRINUX_MIRI_RESERVE_MIB=2048`, `FERRINUX_MIRI_WORKER_MIB=4096`) to run
`rcu::boot_concurrency`. Both expected tests ran exactly once and passed:
`boot_initialization_waits_for_runtime_guards` and
`concurrent_online_initialization_is_serialized` (2 passed, 0 failed, 0
ignored). Raw build, list, execution, result, and job records are preserved.

The pre-fix regression log is `before-fix.log.gz`: the unmodified boot path
panicked with `overlapping kernel state borrow` when another thread held a
GP or per-CPU guard. The fixed path waits for that holder and completes with
one online CPU. The GP poll implementation returns pending without waiting
for a reader while holding its model guards, and production boot callers do
not recursively hold those guards; this does not establish general SMP
closure. Full RCU concurrency, full initialization, real scheduler/IRQ/
migration/hotplug, the full SLUB SMP Miri group, and live page-table/
`VM_ACCOUNT` verification remain open.
