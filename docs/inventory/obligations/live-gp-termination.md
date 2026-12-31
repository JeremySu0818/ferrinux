# User general-protection and termination parity

Status: **open**. The bounded IOPL and unshared-`ioperm` transitions are
implemented, but the original set-ID auxv probe still differs after the denied
`iopl(3)`: the pinned reference reports a general-protection fault and panics
with `Attempted to kill init! exitcode=0x0000000b`, while the candidate halts
without the same diagnostic. The active `smp` obligation also remains
**recheck**.

Raw reference and candidate logs, metadata, and the earlier RFLAGS/GDT
experiments are preserved under `docs/evidence/smp-locking/iopl-transition-20261231/`
and `docs/evidence/smp-locking/ioperm-20261231/`.

The remaining work must trace the actual exception and signal path rather than
printing a sentinel:

- Decode the user #GP frame and instruction pointer, and determine when the
  fault is an I/O permission failure versus an unrelated kernel exception.
- Implement the pinned user-mode signal delivery and init termination behavior,
  including signal number, error code, register state, log content, severity,
  and ordering.
- Preserve the CLI/STI #GP fixup for `iopl_emul == 3`, including its one-time
  diagnostic and instruction-pointer advancement, without confusing it with an
  `out` permission failure.
- Compare the original set-ID probe after the fix, including QEMU exit status,
  panic text, register dump, and any permitted timing variation.
- Keep fork/exec bitmap inheritance, lockdown, and SMP TSS migration as separate
  open obligations; they are not discharged by GP termination parity.

See [the TSS design](../design/x86-iopl-tss.md) and [the bounded `ioperm`
design](../design/x86-ioperm.md) for the implemented bitmap ownership and
failure controls.
