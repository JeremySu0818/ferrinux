# Live x86 IOPL/syscall transition

Status: the bounded per-task `iopl_emul`, capability, return-value, and TSS
bitmap transition is implemented on image `248da4fd…` (build job `450d3ee2b9d2`;
workspace job `810c613014b9`, 2,577 tests with an exact staged-diff receipt);
full `ioperm`, lockdown, GP-termination, and SMP behavior remains **open**. The
active `smp` obligation also remains **recheck**. See
[the exec credential design](../../design/exec-credential-transition.md) for the
credential transition that exposed this gate and [the TSS design](../design/x86-iopl-tss.md)
for layout, ownership, and failure controls.

The pinned operation is `arch/x86/kernel/ioport.c:179-202` (`SYSCALL_DEFINE1(iopl)`):
validate `level <= 3`, return `0` when the level is unchanged, require
`CAP_SYS_RAWIO` (and the lockdown check) only when raising the level, update the
per-thread `iopl_emul` and I/O bitmap, and return `0` on success. With
`CONFIG_X86_IOPL_IOPERM=y`, Linux emulates I/O permission through the TSS bitmap;
it does not patch the user RFLAGS IOPL bits.

The candidate now has:

- `Task::iopl_emul`, preserved by the exec identity update;
- `kernel_syscall::iopl_transition` for old-level validation, same-level and
  lowering behavior, and `CAP_SYS_RAWIO` checks only on raises;
- an explicit syscall output level, separate from the return status, so `-EPERM`
  and `-EINVAL` cannot accidentally change I/O permission;
- TSS `bitmap`/`mapall` storage and a writable GDT copy. `iopl_emul == 3`
  selects the all-port `mapall`; other levels place the base beyond the TSS
  limit. Saved user RFLAGS are no longer written by the payload. Early `entry32`
  retains the original `gdtr32`; only `load_payload_gdt` uses the separate
  `gdtr32_writable` copy.

A four-call ordinary/set-ID probe records raise, same-level, lowering, invalid
level, restore, and the actual RFLAGS IOPL bits. Probe job `abc51444b93c`
passed: ordinary reference required attempt 2 after a missing-marker boot, and
all other boots succeeded on attempt 1. Reference and candidate return sequences
and RFLAGS values match. Ordinary boot exits through isa-debug-exit with QEMU
`99`; denied set-ID execution stays at IOPL 0. The raw logs, attempts, and
comparator are preserved under `docs/evidence/smp-locking/iopl-transition-20261231/`.

The original set-ID auxv probe still exposes a separate trap/termination gap:
after the denied `iopl(3)`, the reference faults on `out` and panics, while the
candidate halts without the same diagnostic. That is not hidden by the bounded
syscall DIFF-PASS and remains part of the open GP/termination work.

Remaining controls before closing the full gate:

- `ioperm` bitmap allocation, sequence numbers, dirty-range updates, TSS limit
  refresh, and per-task ownership;
- `security_locked_down(LOCKDOWN_IOPORT)` and CLI/STI #GP fixup behavior;
- GP signal delivery, panic diagnostics, and termination parity for the original
  set-ID probe;
- fork/exec inheritance and SMP TSS/context-switch migration.

The failed RFLAGS-only and read-only-GDT experiments are retained in the
scratch evidence history; they are not evidence for the final TSS candidate.
