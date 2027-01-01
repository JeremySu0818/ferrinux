# Live clock_gettime subset

Syscall 228 now performs pinned clock lookup, live realtime/monotonic/raw/
coarse/boottime/alarm/TAI reads, negative-target validation, and checked
16-byte user output after a successful callback. Absolute-future monotonic
and alarm `clock_nanosleep` probes also pass on image `a4971972…`; debug and
release workspaces each passed 2,689 tests and the Q35 matrix passed 20/20.

Evidence: `docs/evidence/timekeeping/clock-gettime-20270101/README.md` and
`differential.txt`.

Still open: process/thread and valid negative CPU-clock reads need real CPU-
time task producers and remain `-ENOSYS`; dynamic POSIX clock descriptors,
full scheduler/SMP behavior, signal remainder handling, and time namespaces
remain unimplemented. The `dispatch` and `task` dependency rows remain
`recheck`; this is not a full timekeeping or Ferrinux completion claim.
