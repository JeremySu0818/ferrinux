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

Bounded process/negative CPU-time nanosleep is covered separately in
`live-cpu-nanosleep.md`, including immediate success and the intentional
single-task future timeout. Still open: general POSIX CPU timer creation and
signal delivery, multi-thread/process-group expiry, signal restart and
remainder handling, full alarmtimer queue/RTC suspend wakeup behavior,
time namespaces, and general scheduler/SMP parity. The `dispatch`, `task`, and
`smp` dependency rows remain `recheck`; this is not a full `clock_nanosleep` or
Ferrinux completion claim.
