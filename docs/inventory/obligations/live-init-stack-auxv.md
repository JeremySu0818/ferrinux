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
   `docs/evidence/smp-locking/secure-exec-auxv-20261231/`. File capabilities,
   other LSM exec transitions, and the separate exec credential transition
   (`AT_EUID` remains different in the set-ID probe) remain open. The bounded
   caller assumes executable access, a suid-allowed mount, clear `NO_NEW_PRIVS`,
   initial-namespace mappings, and no unsafe/ptracer restriction
   (`bprm->unsafe == 0`, ptracer capable); S_ISGID additionally requires
   S_IXGRP. Mixed real/effective IDs and unsafe/ptracer transitions remain open.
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
independent producers. The next implementation must trace `prepare_bprm_creds`,
`bprm_creds_from_file`, `begin_new_exec`/`setup_new_exec`, and `commit_creds`
through the live exec caller, then publish the resulting UID/EUID/GID/EGID and
security state. In particular, the set-ID probe's reference `AT_EUID=1000` versus
candidate `AT_EUID=0` must not be hidden or inferred from `AT_SECURE=1`.
The required order is `prepare_bprm_creds` → file set-ID fill →
`begin_new_exec` credential commit → auxv construction. The secure flag must
be captured from the pre-exec state before that commit; the Rust caller
currently builds auxv before its init-task transition and must be reordered
with failure-atomic credential handling. An isolated `prepare_creds` →
`set_cred_ucounts` → `commit` probe confirmed that effective IDs can become
`1000` while real IDs remain `0`; it is design evidence, not production parity.

See [exec credential obligations](live-exec-credentials.md) for the required
prepare/commit ordering and failure cases.

General VFS/rootfs exec, dynamic loader support, and the recorded SMP/RCU/IRQ
gates remain separate open work. Do not close the full-auxv gate until each
producer is connected through a live caller and compared with the pinned
reference.
