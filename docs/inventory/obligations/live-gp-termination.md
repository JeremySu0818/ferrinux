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

A bounded per-task signal/group-exit state unit now exists in
`rust/kernel/task/src/signal.rs`, with focused debug/release tests in
`rust/kernel/task/tests/signal.rs`. It covers forced-signal pending state,
unkillable/default-action transitions, fatal delivery, first group-exit code
preservation, and syscall exit-code shifting. Handler and stop deliveries are
returned explicitly. This is not connected to the hardware #GP entry yet: the
original set-ID mismatch remains open, as do custom signal frames, core dumps,
and the other gates listed above. The failed reproduction and its raw logs are
preserved under `docs/evidence/smp-locking/gp-termination-20261231/repro-head3227/`.

The [order regressions](../../evidence/smp-locking/signal-order-20261231/)
exercise private pending bits, successful synchronous siginfo ordering and
group exit through the published init task. The six non-RT synchronous
numbers each occupy at most one slot. The bounded state cannot represent
sigqueue allocation failure, realtime multiplicity, traced tasks, shared
queues or scheduler wakeups. No hardware fault or signal-frame claim follows.

[Syscall exit](../../evidence/smp-locking/syscall-frame-20261231/) now
reaches the current task and panic restart policy for both x86-64 exit
calls. The hardware #GP path, full panic trace, general thread groups
and reaping remain open.

[Native init entry](../../evidence/smp-locking/elf-entry-20261231/)
now supplies the tested initial register and selector state before the
first user instruction. The control observes a valid IRET frame. User
exception entry and signal delivery still need independent tests.
