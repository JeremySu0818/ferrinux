# Exec credential transition

Status: the bounded newc transition is implemented and verified on inline image
`38fec2f6…`; the general prepared-credential lifecycle remains **open**, and
the active `smp` obligation remains **recheck**. See
[the exec credential transition design](../design/exec-credential-transition.md).

The secure-exec auxv producer is separate from the credentials installed for the
new execution context. The pinned order is `prepare_bprm_creds` → file set-ID
fill → `begin_new_exec` credential commit → auxv construction. The Rust caller
now captures `AT_SECURE` before the guarded commit and constructs auxv from the
committed IDs. Preparation/commit errors return before ELF segment and page-table
writes; later stack failures are past the point of no return.

The bounded transition includes set-ID and filesystem IDs, the no-file-capability
permitted/effective/ambient transitions, privileged-root bounding/inheritable
handling, securebits, initial-namespace ID mapping checks, and saved secureexec.
Ordinary, setuid, setgid, and no-group-execute probes match all 20
producer-backed auxv entries on image `38fec2f6…`, including `AT_EUID=1000`
and `AT_EGID=1000` where applicable. Q35 matrix job `a68416708d5b` passed 20/20;
`reg256` used one PIT retry and both 4096 MiB cases passed on attempt 1. The earlier isolated
`prepare_creds` → `set_cred_ucounts` → `commit` and retention-failure probes remain
design evidence under
`docs/evidence/smp-locking/secure-exec-auxv-20261231/diagnostics/`.

The prepared credential is intentionally inline after a disposable allocation
experiment caused a 4096 MiB exec page fault. The experiment and failed matrix are
preserved under `docs/evidence/smp-locking/exec-credentials-20261231/`; they are
not hidden. The inline model does not cover cred_jar allocation failure at
`prepare_creds`. Existing tests cover retention allocation failure before and
after user/ucount retention, stale commit preservation, and successful retry.
A set-ID exec changes effective IDs but not the real UID, so its normal live path
does not allocate a new user/ucount object.

The raw setuid probe also exposes an independent syscall/boot mismatch: the
reference denies `iopl(3)` after EUID becomes 1000 and faults on `out`, while the
candidate still exits through isa-debug-exit. That gate is tracked separately in
[live-syscall-iopl.md](live-syscall-iopl.md); the auxv DIFF-PASS is not full boot
parity.

Still open: cred_jar allocation failure, LSM prepare/commit hooks, file
capabilities, unsafe/ptracer and NO_NEW_PRIVS transitions, mixed real/effective
IDs, real audit contexts, personality `per_clear`/dumpability, general VFS/rootfs
exec, dynamic loader support, and the recorded SMP/RCU/IRQ gates.
