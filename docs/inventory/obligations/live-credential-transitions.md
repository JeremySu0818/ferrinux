# Credential transition prerequisites

Status: analysis for the next bounded unit; no setuid/setgid or user-namespace
parity is claimed.

The current socket credential producer is intentionally limited to the boot init
credential.  A live unprivileged control still requires a real transition, not a
test-only global switch.  Pinned `kernel/sys.c` `__sys_setuid` shows the required
state and ordering:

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

The existing `Cred` model has uid/gid/fsuid/fsgid and capabilities but no saved
UID/GID or real/effective split sufficient for these transitions.  The payload's
current credential is also immutable and separate from the task identity, so a
real transition requires per-task credential ownership and publication, not a
test-only global mutation.  The next unit must extend that model and the
syscall sink together, then exercise root drop, unprivileged retry, failure
preservation, and the socket priority/debug consumers.  User-namespace creation
and ID mapping remain separate gates.  The bounded first transition only needs
`setuid`/`setgid` and their ID readers; `setresuid`/`setresgid` and their full
saved-ID domain remain later work rather than being silently collapsed into the
same operation.
