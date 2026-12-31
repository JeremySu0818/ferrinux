# Socket priority/debug credentials

Status: bounded initial-credential and socket-option implementation verified
against the reference probe; no general credential, user-namespace, or
privilege parity is claimed.

Pinned `sk_set_prio_allowed` accepts signed values 0 through 6 without a
capability check, then falls back to `CAP_NET_RAW` or `CAP_NET_ADMIN` in the
socket network namespace's user namespace.  Allowed priority values are stored
as `u32`; a privileged negative input therefore round-trips as its signed bit
pattern.  `SO_DEBUG` enables only with `CAP_NET_ADMIN` in the initial namespace
and returns `-EACCES` otherwise; zero clears the flag for any credential.

The candidate reuses `fs_core::permission::Cred`, adds an explicit initial
`UserNamespace`, and provides a root init credential with all valid capability
bits.  `net-core` capability helpers fail closed for unmodeled namespaces and
invalid capabilities.  Dedicated setters preserve the common four-byte import
and error ordering; get handlers expose priority/debug state without a
privilege check.  UID/GID syscall responses now use sink-provided credentials
instead of hard-coded constants.

Host regressions cover root and unprivileged credentials, priority range and
u32 round-trip, debug enable/clear, invalid namespaces/capabilities, and
nonzero sink IDs.  The reference/Rust probe is a complete DIFF-PASS at 1,008
bytes per side, and the staged workspace passed 2,422 tests.  Build job
`f937efbd0e5a` and `xtask verify` also pass; matrix job `5488761a76d0` passed
20/20 with one sanctioned PIT retry.  Evidence is tracked in
`docs/evidence/smp-locking/priority-debug-20261231/`.

Remaining gates: a real unprivileged current-task/credential transition and
user-namespace creation/mapping, exec credential changes, LSM/capability audit
side effects, and general socket families.  No unconditional privilege rule or
live unprivileged parity is claimed by this note.
