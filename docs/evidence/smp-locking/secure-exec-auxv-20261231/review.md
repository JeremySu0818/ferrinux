# Adversarial review — secure-exec auxv producer

## Scope and contract

The Rust scope is `rust/kernel/task/src/exec.rs`, its module export and tests,
and the `f_initial_stack_aux` caller in the x86 payload. The pinned operation is
`alloc_bprm` zero-initialization followed by `security_bprm_creds_for_exec` and
commoncap's privilege-gain decision. The old Rust caller hardcoded
`secure: None`, so ordinary init omitted `AT_SECURE` even though the reference
emitted it.

The new producer is deliberately bounded to newc files without security
xattrs. It computes the resulting effective IDs from S_ISUID and from S_ISGID
with S_IXGRP, applies commoncap's `id_changed` test using the old group
membership, and compares the result with the old real IDs. It does not assign a
value for file capabilities or other LSM transitions.

## Counterexamples and controls

- Ordinary root-owned `/init`: expected `AT_SECURE=0`; the live differential
  matches and includes the entry.
- Different file UID/GID without set-ID bits: expected `AT_SECURE=0`; ownership
  alone is not a privilege transition.
- Setuid to a different UID: expected `AT_SECURE=1`; the live set-ID probe
  matches.
- Setgid group changes: host tests cover both a supplementary-group member and
  a group outside the old membership. The resulting real GID, not just file
  ownership, determines the transition. The live setgid control matches
  `AT_SECURE=1` while retaining `AT_EGID=0` versus reference `1000`.
- S_ISGID without S_IXGRP: the live no-group-execute control matches
  `AT_SECURE=0` and all compared scalar values, directly covering the predicate
  correction.
- Setuid-root with unchanged IDs: expected `AT_SECURE=0`; no privilege gain is
  invented.

## Evidence limits

The ordinary `norandmaps` comparison matches 20 entries and leaves only
`AT_RANDOM` and `AT_SYSINFO_EHDR` absent. The set-ID comparison matches
`AT_SECURE=1`, but the reference changes `AT_EUID` to `1000` while the candidate
keeps `0`; the setgid control similarly leaves `AT_EGID=0` versus reference
`1000`. Those are independent exec credential transition gaps and are recorded
in `diagnostics/full-setuid-comparison.log`, `probes-setuid/comparison.json`,
and `probes-setgid/comparison.json`. They are not hidden by the targeted
secure-exec passes.

VDSO, CRNG bytes, nonzero stack randomization, file capabilities, other LSM
exec transitions, mixed real/effective IDs, unsafe/ptracer transitions, general
VFS exec, and the recorded SMP/RCU/IRQ gates remain open. Q35 matrix job
`0b9c02e32727` passed 20/20; `reg512` and `flag2048` each reached the model on
attempt 2 after one PIT retry.
