# Live signal-mask syscall subset

The bounded init-task implementation now covers native x86-64
`rt_sigprocmask` and `rt_sigpending`: SIG_BLOCK/SIG_UNBLOCK/SIG_SETMASK
transitions, SIGKILL/SIGSTOP filtering, old-mask snapshots, checked user
copies, short and zero-length pending outputs, and pinned error ordering. The
matched probe has 39/41 exact fields; every target-mask/pending field matches.
The two differences are the separate unimplemented `kill` producer and its
blocked-SIGUSR1 pending result. Debug and release exercises each passed 2,707
tests; final Q35 job `6f7348bf2c46` passed 20/20 on image `89dbdfea…`.
See `docs/evidence/signal-masks-20270101/`.

Still open: shared/process pending queues, `kill`/`tgkill` and other normal
signal producers, signal delivery/handlers/restart, multi-thread and
process-group behavior, arbitrary partial user-copy fault recovery, general
scheduler/SMP, and the existing NPROC geometry mismatch. The `task`, `dispatch`,
and `smp` dependency rows remain `recheck`; this is not full signal or
Ferrinux acceptance.
