# Live clock_getres subset

Syscall 229 now performs pinned clock lookup and resolution callbacks with
signed narrowing. Common clocks use the payload's low-resolution tick value,
SCHED CPU clocks use nanosecond resolution, alarm RTC state is checked, and a
null output pointer succeeds only after a successful callback. Non-null output
uses the same checked timespec copy helper as `clock_gettime`.

Evidence: `docs/evidence/timekeeping/clock-getres-20270101/README.md` and
`differential.txt`. The matched probe matches every reference result. Focused
tests passed 115/0; debug and release workspaces each passed 2,690 tests.
The initial matrix attempt failed and is preserved; after a clean control,
fresh Q35 matrix job `c357f2f3e15e` passed 20/20 with all boots on attempt 1.

Still open: real process/thread and valid negative CPU-time task/scheduler
producers for sleep and `clock_gettime`, dynamic POSIX clock descriptors,
full alarmtimer suspend behavior, signal remainder handling, time namespaces,
and general scheduler/SMP parity. The `dispatch` and `task` dependency rows
remain `recheck`; this is not a full timekeeping or Ferrinux completion claim.
