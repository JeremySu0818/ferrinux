# Exec credential transition design

## State and ordering

The pinned exec path has distinct states:

1. Save the current credential and compute `bprm->secureexec` from the file and
   pre-exec security state.
2. Prepare a copied credential and apply file set-ID and security transitions.
3. Commit the prepared credential before constructing the initial auxv.
4. Build auxv using the committed IDs and the saved secure flag.

The bounded newc caller now follows that order in `exec_init_file`: argv/envp
validation and ELF parsing happen first, then `prepare_exec_initramfs` prepares
and applies the transition, `set_cred_ucounts` and the guarded commit complete,
and only then are ELF setup and `f_initial_stack_aux` performed. Thus a preparation
or commit error returns before segment/page-table writes, while later stack
failures are past the exec point of no return.

## Bounded newc rules

For the initial newc/no-xattr path, file capabilities are absent. The transition
clears the proposed permitted set as `get_file_caps` does, applies the
privileged-root bounding/inheritable restoration, handles ambient and effective
sets, and clears `SECBIT_KEEP_CAPS`. S_ISUID changes the proposed effective UID;
S_ISGID changes the proposed effective GID only when S_IXGRP is also present.
Filesystem and saved IDs follow the resulting effective IDs as in commoncap.
If either file ID is unmapped in the initial namespace, both set-ID transitions
are skipped, matching `bprm_fill_uid`.

The caller establishes executable access, a suid-allowed mount, clear
`NO_NEW_PRIVS`, initial-namespace mappings, and no unsafe/ptracer restriction
(`bprm->unsafe == 0`, ptracer capable). Mixed real/effective IDs, unsafe or
ptracer transitions, additional namespaces, and the conditional downgrade leg
remain open. The early boot has no real audit context (`audit_ever_enabled`
starts clear), so the audit call is the pinned dummy-context no-op; a real audit
context remains a separate producer obligation.

## Ownership and failures

The prepared credential remains an inline copied value, as in the earlier bounded
model; it does not allocate through the payload's post-boot global allocator.
A disposable allocation experiment faulted only the 4096 MiB exec path, so it was
reverted rather than hiding a high-memory regression. Preparation retains
user/ucount handles before publication. Retention failure, security failure,
ucount failure, and stale commit leave the current credential and handles intact
and release the prepared owner. Retry after failure is possible without leaking
handles. Linux `commit_creds` returns zero after preparation; Rust `Busy` is a
distinct failure state and is not hidden as success.

The set-ID exec path changes effective IDs but not the real UID, so its normal
live path does not allocate a new user/ucount object. The existing prepared
credential tests separately cover allocation failure before and after retention.
The inline representation does **not** model the cred_jar allocation failure at
`prepare_creds`; that remains an explicit model gap and must not be described as
covered by the new exec tests.

## Controls and evidence

- Ordinary root and non-root files: unchanged IDs and `AT_SECURE=0`.
- Setuid and setgid transitions: committed effective IDs and `AT_SECURE=1`.
- S_ISGID without S_IXGRP: no GID transition and `AT_SECURE=0`.
- Retention-allocation failure and stale-commit controls preserve the old/concurrent
  state and permit a successful retry; the inline prepare-allocation gap stays open.
- Ordinary, setuid, setgid, and no-group-execute live auxv comparisons match all
  20 producer-backed entries on the bounded candidate, including `AT_EUID=1000`
  and `AT_EGID=1000` where applicable. Q35 matrix job `a68416708d5b` passed
  20/20; `reg256` used one PIT retry and both 4096 MiB cases passed on attempt 1.

The raw setuid probe also exposes an independent syscall/boot mismatch: the
reference denies `iopl(3)` after the EUID transition and faults on `out`, while
the candidate still exits through isa-debug-exit. That is recorded in
[the IOPL obligation](../inventory/obligations/live-syscall-iopl.md); it is not
hidden by the auxv DIFF-PASS.

File capabilities, other LSM prepare/commit hooks, general VFS exec, personality
`per_clear`/dumpability transitions, real audit contexts, and the recorded
SMP/RCU/IRQ gates remain outside this bounded design.
