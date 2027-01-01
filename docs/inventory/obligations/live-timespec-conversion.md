# Live timespec conversion boundary

The pinned `timespec64_to_ns` and `timespec64_to_ktime` helpers now apply the
`KTIME_SEC_*` boundaries from `include/linux/time64.h` and
`include/linux/ktime.h` instead of wrapping large seconds values. The upper
`timespec64_to_ktime` clamp remains distinct from the two-ended
`timespec64_to_ns` clamp.

Evidence: `docs/evidence/timekeeping/timespec-conversion-20270101/README.md`.
The candidate passed 17/17 focused tests in debug and release, 2,685 workspace
tests in both profiles, payload verification, and a fresh 20/20 Q35 matrix on
image `d0a6726996294883ed0c06af4f4136027a06d80704679fa9b71c91e49aba2fc0`.

This does not close the timekeeping subsystem or the full rewrite. Live clock
transitions, scheduler/timer behavior, and the remaining CPU-time and full
`clock_nanosleep` work remain open; the active `smp` dependency recheck is
unchanged.
