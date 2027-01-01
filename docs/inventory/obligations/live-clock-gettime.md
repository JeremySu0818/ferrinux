# Live clock_gettime subset

Syscall 228 now performs pinned clock lookup, live realtime/monotonic/raw/
coarse/boottime/alarm/TAI reads, negative-target validation, and checked
16-byte user output after a successful callback. The bounded init-task CPU-
time producer also covers process/thread and valid negative PROF, VIRT, and
SCHED reads; absolute-future monotonic and alarm sleep probes remain covered.

Evidence: `docs/evidence/timekeeping/clock-gettime-20270101/README.md` and
`differential.txt`, plus the matched CPU-time producer probes in
`docs/evidence/cpu-accounting-20270101/`.

Still open: process/thread and negative CPU-clock `clock_nanosleep`, dynamic
POSIX clock descriptors, full scheduler/SMP behavior, signal remainder
handling, and time namespaces remain unimplemented. The `dispatch`, `task`,
and `smp` dependency rows remain `recheck`; this is not a full timekeeping or
Ferrinux completion claim.
