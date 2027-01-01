# Live SIGEV_NONE POSIX CPU timer subset

The bounded init-task registry now implements timer creation, relative and
absolute set, get, overrun query, and deletion for `SIGEV_NONE` CPU clocks.
IDs, intervals, deadlines, old values, and cleanup are real dynamic state. The
matched lifecycle has 56/56 non-timing fields matching, including all 32
return-code/ID fields; four time-dependent nanosecond remainders are recorded
separately. Debug and release workspaces each passed 2,699 tests, and Q35 matrix
job `6fd0e32cf501` passed 20/20 on image `6321c509…`.

Evidence: `docs/evidence/posix-none-timers-20270101/README.md` and
`differential.txt`, including raw lifecycle logs and preserved ordering/lint
counterexamples.

Still open: signal-producing notification modes, common and dynamic clock timer
producers, signal delivery and restart, multi-thread/process-group expiry, the
rest of `update_process_times`, tick-overlap/IRQ/steal adjustments, NOHZ,
general task groups, migration/hotplug, and SMP. The `task`, `dispatch`, and
`smp` dependency rows remain `recheck`; this is not a full POSIX timer,
scheduler, or Ferrinux completion claim.
