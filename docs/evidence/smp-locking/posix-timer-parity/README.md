# SIGEV_NONE timer allocation and interval parity

At `kernel/time/posix-timers.c:424-505`, Linux allocates the timer before
assigning an ID and returns `-EAGAIN` on allocation failure. Ferrinux now
reserves timer storage fallibly before advancing the ID, using the existing
`timer_create` error path. Injected allocation failure through the current task
leaves the registry empty and the first ID available for the next call.

At `kernel/time/posix-cpu-timers.c:122-148`, each accepted binary increment
decreases the residual delta. With absolute expiry 5 ns, interval 3 ns and
sample 9 ns, the first sample formerly returned 5 ns. It now returns 2 ns, then
1 ns at sample 10 ns. Setting a new expiry at sample 11 ns reads 3 ns remaining.
The failing focused run is retained in `run.tar.gz`.

All 13 focused task tests passed in debug and release. Task fmt and Clippy
passed. The staged workspace passed 2,800 tests. The image built and verified,
and all 20 Q35 comparisons passed on eight first-attempt boots. The matched
SIGEV_NONE edge probe has 72 identical fields out of 77, including all return
codes and timer IDs. The remaining five fields are CPU-time remainders, with
the observed repeating timer remainder inside `(0, interval]` on each kernel.
The archive holds the commands, image identity, raw results and comparison.

Allocation failure was injected in the host task test. The live probe covers
the normal lifecycle and syscall error ordering. Signal queues, common and
dynamic timers, other task groups and general SMP remain open.
