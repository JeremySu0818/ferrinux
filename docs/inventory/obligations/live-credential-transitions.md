# Credential transition prerequisites

Status: bounded initial-namespace setuid/setgid/setresuid/setresgid/getresuid/
getresgid/setfsuid/setfsgid/setregid transitions pass on image `bc6feb26…`.
Final2 `setreuid` candidate image `13776c26…` passes `xtask verify`, 2461
workspace tests, and the 42-line live DIFF-PASS; Q35 matrix job `b2bfad5e50ff`
passed 20/20 (one `reg2048` PIT retry; the other seven boots were first-attempt
successes). No general credential, user-namespace, or runtime parity is claimed.

The socket credential producer is limited to the initial user namespace and the
published init task.  A live unprivileged control uses the real per-task
transition, not a test-only global switch.  Pinned `kernel/sys.c` `__sys_setuid`
shows the required state and ordering:

- validate the UID in the current user namespace before preparing credentials;
- `CAP_SETUID` in that namespace permits setting real, effective, saved, and
  filesystem IDs together;
- an unprivileged caller may select only the real or saved UID, with `EPERM`
  otherwise;
- filesystem IDs follow the effective ID, and commit/abort must preserve the
  old credential on every failure.

`setgid` has the analogous `CAP_SETGID` rules: a privileged call sets real,
effective, saved, and filesystem GIDs; an unprivileged call may select the real
or saved GID for the effective/filesystem IDs, with `EPERM` otherwise.

`setresuid` additionally implements the three-ID sentinel domain, the no-op
check before permission checks, independent real/effective/saved new-ID tests,
and `fsuid = euid` followed by the same capability fixup.  Its live probe and
pre-implementation `ENOSYS` control are under
`docs/evidence/smp-locking/setresuid-20261231/`.  `setresgid` implements the
analogous three-GID sentinel, no-op, new-ID, and `fsgid = egid` rules without
invoking the UID capability fixup; its corrected probe also drops UID before
testing unprivileged denials.  Evidence is under
`docs/evidence/smp-locking/setresgid-20261231/`.  `getresuid` and `getresgid`
use ordered, fallible per-pointer writes and preserve earlier writes when a
later pointer faults; their corrected probe covers all three fault positions.
Evidence is under `docs/evidence/smp-locking/getres-20261231/`.  `setfsuid` and
`setfsgid` return the previous filesystem ID on every path, permit only current
real/effective/saved/filesystem IDs unless capable, and apply the pinned FS
capability mask on UID filesystem transitions.  Evidence is under
`docs/evidence/smp-locking/setfs-20261231/`.  `setregid` implements the pinned
BSD-style real/effective/saved GID rules with independent permission checks and
failure atomicity.  Evidence is under
`docs/evidence/smp-locking/setregid-20261231/`; that probe does not establish every
possible saved-ID selection or non-initial namespace mapping.  Final2's
`setreuid` path implements `set_user`, ucount ownership, prepared-credential
commit/abort, commoncap/SELinux hooks, and fail-closed handling for unpublished
task slots; its evidence is under
`docs/evidence/smp-locking/setreuid-final2-20261231/`. Earlier candidates are
superseded. The exact memblock-estimated NPROC producer remains an open gate.

The shared `Cred` model lives in the lower-level task crate and includes
real/effective/saved/filesystem IDs plus permitted, effective, and ambient
capability sets.  `Task` and `TaskIdentity` carry that credential, and guarded
`current_task_mut()` provides copy-then-commit transitions with revalidation
under the guard.  Only the separately published init task receives `init_cred`; other
task slots fail closed until a real producer exists.  `CAP_FULL_SET` is the
pinned `CAP_VALID_MASK` (bits 0 through `CAP_LAST_CAP`), not all 64 bits.
`cap_emulate_setxuid` clears capabilities on a root-to-nonroot UID drop and
restores effective capabilities from the permitted set when euid becomes zero.
The syscall sink uses the same per-task producer, and `geteuid`/`getegid` read
the effective IDs rather than the filesystem IDs.  The bounded transitions are
verified with root drop, unprivileged saved-ID retry, failure preservation, and
the socket priority/debug consumers.  The corrected `setreuid` path adds
prepared-credential copy/commit/abort, dynamic user/ucount registry ownership,
SELinux initial security-blob copying, commoncap fixups, allocation-error
regressions, and destination-counter NPROC updates.  Credential-slab allocation,
the exact memblock-estimated NPROC producer, general LSM/audit hooks,
user-namespace creation/mapping, exec credential changes, runtime NPROC/sysctl
mutation, securebits/keep-caps variations beyond the tested helper, and general
user-memory mappings beyond the init ELF/stack remain open.  The pinned defconfig has `CONFIG_SECURITY_SAFESETID` unset;
SafeSetID and other LSM policy/audit effects remain open.  No full
`__sys_setuid`/`__sys_setgid`/`__sys_setresuid`/`__sys_setresgid`/`__sys_getresuid`/
`__sys_getresgid`/`__sys_setregid`/`__sys_setreuid` parity is claimed.
