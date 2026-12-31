# Exec credential transition design

## State and ordering

The pinned exec path has distinct states:

1. Save the current credential and compute `bprm->secureexec` from the file and
   pre-exec security state.
2. Prepare a copied credential and apply file set-ID and security transitions.
3. Commit the prepared credential before constructing the initial auxv.
4. Build auxv using the committed IDs and the saved secure flag.

The Rust caller currently builds auxv before its init-task transition. The next
implementation must restore that order without changing the ordinary exec
result or hiding a failed commit.

## Bounded newc rules

For the initial newc/no-xattr path, file capabilities are absent. S_ISUID
changes the proposed effective UID; S_ISGID changes the proposed effective GID
only when S_IXGRP is also present. Filesystem IDs follow the resulting
effective IDs as in commoncap. Ordinary ownership without set-ID bits does not
change credentials. The caller must establish executable access, a suid-allowed
mount, clear `NO_NEW_PRIVS`, initial-namespace mappings, and no unsafe/ptracer
restriction (`bprm->unsafe == 0`, ptracer capable); other cases, including
mixed real/effective IDs and unsafe/ptracer transitions, remain open.

## Ownership and failures

Preparation retains user/ucount handles before publication. Allocation failure
before or after retention leaves the old credential and handles intact. A stale
snapshot or busy commit is not success and must not overwrite a concurrent
transition. Retry after failure must be possible without leaking handles.
Linux `commit_creds` returns zero after preparation; Rust `Busy` is a distinct
failure state.

## Required controls

- Ordinary root and non-root files: unchanged IDs and `AT_SECURE=0`.
- Setuid and setgid transitions: committed effective IDs and `AT_SECURE=1`.
- S_ISGID without S_IXGRP: no GID transition and `AT_SECURE=0`.
- Allocation failure before/after retention and at commit: old state intact,
  then successful retry.
- Ordinary and set-ID live auxv comparisons, including the independent
  `AT_EUID`/`AT_EGID` observations until the credential commit is connected.

The bounded ID predicate is not a complete commoncap implementation. The next
milestone must also port and test `handle_privileged_root`, downgrade,
ambient/permitted/effective capability, and `NO_NEW_PRIVS` behavior rather than
reusing the syscall `cap_emulate_setxuid` helper as an exec proof.

Isolated `prepare_creds` → `set_cred_ucounts` → `commit` and retention-failure
probes passed, including preservation of the old credential and successful
retry. Their raw logs are under
`docs/evidence/smp-locking/secure-exec-auxv-20261231/diagnostics/`; they are
design evidence, not production parity.

File capabilities, other LSM hooks, general VFS exec, and the recorded
SMP/RCU/IRQ gates remain outside this bounded design.
