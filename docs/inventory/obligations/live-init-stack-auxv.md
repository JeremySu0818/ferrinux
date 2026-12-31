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
2. **Secure exec / `AT_SECURE` — bounded newc producer implemented.** The
   `task::exec::secure_exec_initramfs` producer uses the live file mode/IDs and
   current credentials/groups. Ordinary and set-ID live probes match
   `AT_SECURE=0` and `AT_SECURE=1`, respectively; see
   `docs/evidence/smp-locking/secure-exec-auxv-20261231/`. The bounded exec
   credential transition now also commits the proposed set-ID/filesystem IDs
   before auxv construction; the earlier `AT_EUID`/`AT_EGID` mismatches are
   covered by the follow-up probes, not hidden. File capabilities, other LSM
   exec transitions, the inline cred_jar allocation model gap, and the independent
   `iopl` syscall/boot gate remain open. The bounded caller assumes executable
   access, a suid-allowed mount, clear `NO_NEW_PRIVS`, initial-namespace mappings,
   and no unsafe/ptracer restriction (`bprm->unsafe == 0`, ptracer capable);
   S_ISGID additionally requires S_IXGRP. Mixed real/effective IDs and
   unsafe/ptracer transitions remain open.
3. **CRNG / `AT_RANDOM`.** Trace `fs/binfmt_elf.c:222-229`: obtain 16 bytes
   through the real `get_random_bytes` producer, allocate/copy them to the
   initial stack, and preserve the `-EFAULT` path on copy failure. No random
   bytes or pointer may be synthesized.
4. **Stack randomization.** Trace `setup_arg_pages` /
   `randomize_stack_top(STACK_TOP)` and `arch_align_stack`. A real offset and
   its alignment/failure behavior are required; the existing zero offset is a
   bounded model, not parity.

## Secure-exec follow-up

Image `7e774af824ef32fcf3a52dded25b236a4cdce2a6aebd3e92c0504c662acd257f`
passes build/verify, workspace job `d8faf4cb7fca` (**2,568 passed**, zero failed
and zero ignored), and the ordinary `norandmaps` differential with 20 matching
entries including `AT_SECURE=0`. Setuid and setgid controls match `AT_SECURE=1`
while exposing the open `AT_EUID`/`AT_EGID` exec-credential mismatches;
S_ISGID without S_IXGRP matches `AT_SECURE=0`. Q35 matrix job `0b9c02e32727`
passed 20/20; `reg512` and `flag2048` each reached the model on attempt 2 after
one PIT retry. Evidence: `docs/evidence/smp-locking/secure-exec-auxv-20261231/`.

## Exec credential transition

The set-ID probe shows that `AT_SECURE` and the exec credential state are
independent producers. The bounded implementation now traces
`prepare_bprm_creds` → file set-ID fill → `begin_new_exec` credential commit →
auxv construction through the live init caller. It captures the secure flag
before the guarded commit and publishes the resulting UID/EUID/GID/EGID and
capability state. Ordinary, setuid, setgid, and no-group-execute probes match
all 20 producer-backed entries on the bounded candidate; the earlier reference
`AT_EUID=1000` versus candidate `AT_EUID=0` mismatch is therefore covered, not
inferred from `AT_SECURE=1`.

The prepared credential remains inline after the 4096 MiB allocation experiment
was reverted. The inline cred_jar allocation-failure model gap, general LSM and
capability transitions, and the independent `iopl` syscall/boot mismatch remain
open. See [exec credential obligations](live-exec-credentials.md) and
[live-syscall-iopl.md](live-syscall-iopl.md) for the exact remaining cases and
raw evidence.

General VFS/rootfs exec, dynamic loader support, and the recorded SMP/RCU/IRQ
gates remain separate open work. Do not close the full-auxv gate until each
producer is connected through a live caller and compared with the pinned
reference.
