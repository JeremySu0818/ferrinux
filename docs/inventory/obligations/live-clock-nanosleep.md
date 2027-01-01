# Live clock_nanosleep subset

Syscall 230 now has pinned clock lookup/precheck ordering, signed argument
narrowing, shared checked timespec import, live common-clock relative and
absolute sleeps, and normal realtime/boottime alarm sleeps with RTC and
`CAP_WAKE_ALARM` checks. The final image `e436fe1e…` passes 2,688 workspace
tests in both profiles and a 20/20 Q35 matrix. The matched non-hanging probe
has 35 matching fields and two explicitly open process-CPU fields; the
capability-denial probe also matches the pin.

Evidence: `docs/evidence/timekeeping/clock-nanosleep-20270101/README.md` and
`differential-final.txt`.

Still open: real process/negative CPU-time task and timer producers (valid
sleep and `clock_gettime` requests remain `-ENOSYS`, and the reference
`PROCESS_1MS` probe timed out),
full alarmtimer queue/RTC suspend wakeup behavior, absolute-future and signal
remainder coverage, time namespaces, and general scheduler/SMP parity. The
`dispatch`, `task`, and `smp` dependency rows remain `recheck`; this is not a
full `clock_nanosleep` or Ferrinux completion claim.
