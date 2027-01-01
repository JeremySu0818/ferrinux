# Live getcpu subset

Syscall 309 now writes the current CPU and then its node to optional user
pointers, ignoring the unused argument and preserving partial writes when
either copy faults. The payload uses `task::current_cpu()` and the established
single-node topology guard; multi-node mappings remain fail-loud rather than
being silently collapsed.

Evidence: `docs/evidence/getcpu-20270101/README.md`.

Focused tests passed 116/0, and debug and release workspaces each passed 2,691
tests. Payload build and verification passed on image `ff361c64…`, and the
matched probe matched every reference result. The initial matrix failed 18/20
because of a truncated flag512 capture; a focused control passed both affected
checks. Fresh matrix job `5666a6cd71f5` passed 20/20 with all boots on attempt
1; earlier failed attempts remain preserved.

Still open: multi-node CPU-to-node mappings, CPU migration/hotplug, full
scheduler/SMP behavior, and POSIX CPU-time timer expiry for process/CPU-time
sleep. The bounded `clock_gettime` producer is covered separately in
`docs/inventory/obligations/live-cpu-accounting.md`. The `dispatch`, `task`, and
`smp` dependency rows remain `recheck`.
