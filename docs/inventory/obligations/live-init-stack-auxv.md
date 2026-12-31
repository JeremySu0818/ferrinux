# Initial exec-stack auxv — remaining producers

Status: partially addressed; the active `smp` obligation remains **recheck**.

The bounded initial-stack milestone on image `74b6910a…` emits 19
producer-backed entries. Its filtered `norandmaps` differential, workspace job
`f5e641d26d75` (2,564 passed), and Q35 matrix job `caec05b5b958` (20/20) pass.
The builder preserves checked pointer arithmetic, string order, alignment, and
failure-atomic preflight. Evidence:
`docs/evidence/smp-locking/init-stack-auxv-20261231/`.

The following producers are still absent and must remain absent rather than
being assigned synthetic values:

1. **VDSO / `AT_SYSINFO_EHDR`.** Trace `arch/x86/entry/vdso/vma.c`
   (`map_vdso_once`, `map_vdso`, and `current->mm->context.vdso`) and
   `arch/x86/include/asm/elf.h` (`ARCH_DLINFO`). A real VDSO image and mm/VMA
   ownership must exist before the auxv pointer is published; `ARCH_DLINFO`
   ordering must be preserved.
2. **Secure exec / `AT_SECURE`.** Trace `fs/exec.c` and `fs/binfmt_elf.c`
   (`bprm->secureexec`). The producer needs the actual exec/security state and
   its task credentials; the current optional field is not permission to emit
   zero or one unconditionally.
3. **CRNG / `AT_RANDOM`.** Trace `fs/binfmt_elf.c:222-229`: obtain 16 bytes
   through the real `get_random_bytes` producer, allocate/copy them to the
   initial stack, and preserve the `-EFAULT` path on copy failure. No random
   bytes or pointer may be synthesized.
4. **Stack randomization.** Trace `setup_arg_pages` /
   `randomize_stack_top(STACK_TOP)` and `arch_align_stack`. A real offset and
   its alignment/failure behavior are required; the existing zero offset is a
   bounded model, not parity.

General VFS/rootfs exec, dynamic loader support, and the recorded SMP/RCU/IRQ
gates remain separate open work. Do not close the full-auxv gate until each
producer is connected through a live caller and compared with the pinned
reference.
