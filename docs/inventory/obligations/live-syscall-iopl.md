# Live x86 IOPL/syscall transition

Status: **open**. The active `smp` obligation remains **recheck**. See
[the exec credential design](../../design/exec-credential-transition.md) for the
credential transition that exposed this independent gate.

The pinned operation is `arch/x86/kernel/ioport.c:179-202` (`SYSCALL_DEFINE1(iopl)`):
validate `level <= 3`, return `0` when the level is unchanged, require
`CAP_SYS_RAWIO` (and the lockdown check) only when raising the level, update the
per-thread `iopl_emul` and I/O bitmap, and return `0` on success. The payload's
`InitSyscallSink::iopl` currently assumes a root init task, accepts every valid
level without a capability check, and returns the requested level instead of the
pinned return value.

The setuid live probe on image `a8860692…` makes the mismatch observable after
the new credential commit. The reference changes EUID to 1000, denies `iopl(3)`,
then faults on the probe's `out` instruction and panics; the candidate still
performs the isa-debug-exit. Raw reference and candidate logs, metadata, and the
auxv-only comparison are preserved under
`docs/evidence/smp-locking/exec-credentials-20261231/probes/setuid/`.
The earlier secure-exec evidence contains the same reference-side post-auxv
panic; it was not full boot parity.

Required controls before closing this gate:

- Root raising I/O privilege succeeds with return `0` and the correct saved
  RFLAGS IOPL bits; an unprivileged raising attempt returns `-EPERM` without
  changing RFLAGS or task state.
- Same-level requests return `0` without a new capability check; lowering is
  allowed; levels greater than 3 return `-EINVAL`.
- Per-task `iopl_emul`, I/O-bitmap/TSS update, fork/exec inheritance, lockdown,
  and `ioperm` interactions are traced through real callers rather than inferred
  from the init-task shortcut.
- The setuid probe's post-auxv behavior is compared again after the syscall fix;
  the auxv DIFF-PASS alone is not sufficient.

The failed 4096 MiB matrix experiment that motivated the inline prepared-credential
correction is preserved separately under
`docs/evidence/smp-locking/exec-credentials-20261231/matrix-failed-40a442707ab7/`.
It is not an IOPL result and must not be used to close this gate.
