# Live CPU-time nanosleep subset

The bounded init-task producer now handles process and valid negative CPU-clock
nanosleep requests. Zero and already-expired requests return immediately;
future requests arm a CPU-deadline timer, mark the task off-CPU, and wait for
tick-driven expiry rather than using wall time. The immediate differential has
38 matching return-code fields, and the future single-task probe times out on
both reference and Rust after only the start marker.

Evidence: `docs/evidence/cpu-nanosleep-20270101/README.md` and
`differential.txt`, including raw immediate and timeout logs. Debug and release
workspaces each passed 2,696 tests, and Q35 matrix job `86d277d784d3` passed
20/20 on image `7ae2a407…`. The bounded SIGEV_NONE timer lifecycle is covered
separately in `live-posix-none-timers.md`.

Still open: signal-producing notification modes, general POSIX CPU timer
creation and signal delivery,
multi-thread/process-group expiry, signal restart and remainder handling, the
rest of `update_process_times`, tick-overlap/IRQ/steal adjustments, NOHZ,
dynamic POSIX clocks, general task groups, migration/hotplug, and SMP. The
`task`, `dispatch`, and `smp` dependency rows remain `recheck`; this is not a
full `clock_nanosleep`, scheduler, or Ferrinux completion claim.
