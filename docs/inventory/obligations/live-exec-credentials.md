# Exec credential transition

Status: open; the active `smp` obligation remains **recheck**. See
[the exec credential transition design](../design/exec-credential-transition.md).

The secure-exec auxv producer is separate from the credentials installed for the
new execution context. The pinned order is `prepare_bprm_creds` → file set-ID
fill → `begin_new_exec` credential commit → auxv construction. The secure flag
must be captured from the pre-exec state before that commit. The Rust caller
currently builds auxv before its init-task transition and must be reordered with
failure-atomic credential handling.

An isolated `prepare_creds` → `set_cred_ucounts` → `commit` probe confirmed that
effective IDs can become `1000` while real IDs remain `0`. Its raw log is
preserved at
`docs/evidence/smp-locking/secure-exec-auxv-20261231/diagnostics/credential-commit-probe.log`.
A second isolated failure-injection probe confirmed that retention failure
preserves the old credential and a retry succeeds; its raw log is
`docs/evidence/smp-locking/secure-exec-auxv-20261231/diagnostics/credential-failure-probe.log`.
Both are design evidence, not production parity.

The next implementation must cover the complete prepared-credential lifecycle:
set-ID and filesystem IDs, capability and securebits transitions, user/ucount
ownership, LSM prepare/commit hooks, allocation and commit failure unwind, and
the actual auxv consumer. Linux `commit_creds` returns zero after preparation;
a Rust `Busy` result instead denotes a stale snapshot and must not be hidden as
success. Setuid and setgid live probes currently retain the
independent `AT_EUID`/`AT_EGID` mismatches; do not hide them by changing only
the auxv printer or inferring IDs from `AT_SECURE`. The syscall-oriented
`cap_emulate_setxuid` helper is not proof of the exec `cap_bprm_creds_from_file`
capability rules; implement and test that path separately, including
`handle_privileged_root`, downgrade, ambient/permitted/effective capability,
and `NO_NEW_PRIVS` legs. Inject allocation failure
before and after user/ucount retention and at commit; verify the old credential
and handles remain intact, then retry successfully.

General VFS/rootfs exec, dynamic loader support, file capabilities, other LSM
transitions, and the recorded SMP/RCU/IRQ gates remain separate open work.
