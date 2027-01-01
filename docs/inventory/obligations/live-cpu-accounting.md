# Live CPU-time accounting subset

The bounded init-task producer now samples raw tick-accounted user/system time
and continuous scheduler runtime. `clock_gettime` covers process/thread and
valid negative PROF, VIRT, and SCHED CPU clocks, with pinned target validation
and checked timespec output. The periodic tick callback uses the interrupted
IRQ frame's user mode and does not charge descheduled sleep waits.

Evidence: `docs/evidence/cpu-accounting-20270101/README.md` and
`differential.txt`, including matched reference/Rust probes and preserved
counterexamples. Bounded CPU-time nanosleep and SIGEV_NONE timer lifecycle are
covered separately in `live-cpu-nanosleep.md` and `live-posix-none-timers.md`.

Still open: signal-producing notification modes, general POSIX CPU timer
creation and signal delivery,
multi-thread/process-group expiry, signal restart and remainder handling, the
rest of `update_process_times` (local timers, RCU, scheduler, and POSIX CPU
timers), tick-overlap/IRQ/steal adjustments, NOHZ, dynamic POSIX clocks,
general task groups, migration/hotplug, and SMP. The `task`, `dispatch`, and
`smp` dependency rows remain `recheck`; this is not a full timekeeping,
scheduler, or Ferrinux completion claim.
