# User general-protection and termination parity

Status: partially addressed; the active `smp` obligation remains **recheck**.
The bounded IOPL and unshared-`ioperm` transitions are implemented, and a new
user-#GP entry captures the hardware `pt_regs`, emits the pinned trap/VMA
record, drives the existing SIGSEGV/init-exit producer, and emits the bounded
post-panic short register records from that frame and the checked user mapping.
On image `9560c02c48843d4dd8d14dfa9a697cfefde10358fea0a7d82c3671bbbe0a717b`,
the set-ID probe matches the trap prefix, IP, VMA suffix, panic text/exit code,
orderly QEMU exit, RIP/opcode records, EFLAGS, and several general-register
records. Its initial-stack SP, RBX, and R14 still differ, and the reference
CPU/hardware-name/call-trace records are not produced. The full GP termination
gate therefore remains open; see
`docs/evidence/smp-locking/gp-termination-20261231/probe-regs-20270101/`.
The new image's Q35 matrix passed 20/20; `reg256` used attempt 2 after one PIT
retry and every other boot used attempt 1; see
`docs/evidence/smp-locking/gp-termination-20261231/matrix-regs-20270101/`.
The initial-stack comparison
also exposes missing `AT_SYSINFO_EHDR`/`AT_RANDOM` and random-byte producers;
those remain tracked in [the initial exec-stack auxv obligation](live-init-stack-auxv.md).

Raw reference and candidate logs, metadata, and the earlier RFLAGS/GDT
experiments are preserved under `docs/evidence/smp-locking/iopl-transition-20261231/`
and `docs/evidence/smp-locking/ioperm-20261231/`.

The remaining work must trace the actual exception and signal path rather than
printing a sentinel:

- Complete the user #GP fixup classification, including when the fault is an
  I/O permission failure versus an unrelated kernel exception; the basic CPL3
  frame decode and register records are already bounded progress, not closure.
- Complete the pinned user-mode signal delivery and init termination behavior,
  including the remaining signal, register, log-content, severity, and ordering
  requirements.
- Preserve the CLI/STI #GP fixup for `iopl_emul == 3`, including its one-time
  diagnostic and instruction-pointer advancement, without confusing it with an
  `out` permission failure.
- Complete the original set-ID comparison after the remaining fixes, including
  QEMU exit status, panic text, register dump, and permitted timing variation;
  the bounded register comparison is in `probe-regs-20270101/` and remains
  DIFF-FAIL.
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
returned explicitly. The new user-#GP entry uses this producer for the default
SIGSEGV path; custom signal frames, core dumps, handler/stop delivery, and the
other gates listed above remain open. The earlier failed reproduction and its
raw logs are preserved under
`docs/evidence/smp-locking/gp-termination-20261231/repro-head3227/`.

The [order regressions](../../evidence/smp-locking/signal-order-20261231/)
exercise private pending bits, successful synchronous siginfo ordering and
group exit through the published init task. The six non-RT synchronous
numbers each occupy at most one slot. The bounded state cannot represent
sigqueue allocation failure, realtime multiplicity, traced tasks, shared
queues or scheduler wakeups. No hardware fault or signal-frame claim follows.

[Syscall exit](../../evidence/smp-locking/syscall-frame-20261231/) now
reaches the current task and panic restart policy for both x86-64 exit
calls. The full hardware #GP path, panic trace, general thread groups
and reaping remain open.

[Native init entry](../../evidence/smp-locking/elf-entry-20261231/)
now supplies the tested initial register and selector state before the
first user instruction. The control observes a valid IRET frame. Full user
exception frames and signal delivery still need independent tests.
