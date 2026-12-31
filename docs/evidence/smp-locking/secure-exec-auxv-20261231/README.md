# Secure-exec initial auxv producer — 2026-12-31

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Final candidate image: `7e774af824ef32fcf3a52dded25b236a4cdce2a6aebd3e92c0504c662acd257f`.

## Implementation

`rust/kernel/task/src/exec.rs` computes `bprm->secureexec` for the newc/no-xattr
exec path from the actual file mode, UID/GID, current credentials, and group
membership. `f_initial_stack_aux` receives the live `FwFile` and emits
`AT_SECURE` from that producer. Ordinary file ownership without set-ID bits
does not set secure-exec; set-ID transitions do. S_ISGID additionally requires
S_IXGRP, matching `bprm_fill_uid`. The bounded caller assumes executable
access, a suid-allowed mount, clear `NO_NEW_PRIVS`, and initial-namespace
mappings. File capabilities and other LSM exec transitions remain open.

The host tests cover ordinary ownership, setuid changes, setgid changes,
supplementary-group membership, and S_ISGID without S_IXGRP. Existing ELF stack
tests continue to cover optional auxv emission and pointer/layout behavior.

## Live differentials

- `probes-norandmaps/`: ordinary `/init` matches the reference for 20
  producer-backed entries, including `AT_SECURE=0`. Only `AT_RANDOM` and
  `AT_SYSINFO_EHDR` remain absent. Scalar values, strings, pointer order, and
  alignment match.
- `probes-setuid/`: a setuid initramfs entry produces `AT_SECURE=1` on both
  sides. The separate exec credential mismatch remains visible:
  reference `AT_EUID=1000`, candidate `AT_EUID=0`.
- `probes-setgid/`: a setgid entry with group execute produces `AT_SECURE=1` on
  both sides; the separate mismatch is reference `AT_EGID=1000`, candidate
  `AT_EGID=0`.
- `probes-no-group-exec/`: S_ISGID without S_IXGRP produces `AT_SECURE=0` and
  matching scalar values, directly covering the predicate correction.

The targeted set-ID comparisons do not claim full auxv or exec-credential
parity. `diagnostics/full-setuid-comparison.log` preserves the earlier failed
full comparison, and `diagnostics/superseded-*/` preserves the earlier image's
records. The earlier image and its matrix were superseded by the S_ISGID/S_IXGRP
correction.

## Verification

- Build job `f3576e671e6a` and `xtask verify` pass; the corrected build record
  and raw logs are preserved here.
- Corrected workspace job `d8faf4cb7fca` passed **2,568 tests**, zero failed
  and zero ignored across 416 result groups, with the exact corrected Rust
  snapshot and original compressed log preserved here.
- The new task tests pass in debug and release, and the payload retains the
  same 46-warning Clippy baseline with no new or removed diagnostics.
- Q35 matrix job `0b9c02e32727` passed **20/20 DIFF-PASS**. `reg512` and
  `flag2048` each reached the model on attempt 2 after one PIT retry; all other
  boots succeeded on attempt 1. All comparisons, attempts, metadata, and raw
  boots are preserved under `matrix/`.

The reproducers accept `AUXV_INITRAMFS`, `AUXV_OUT`, and `EXPECT_SECURE`;
repository-relative initramfs variants and their hashes are under `initramfs/`
and `input.sha256`.

VDSO, CRNG bytes, nonzero stack randomization, file capabilities, general LSM
exec transitions, and the exec credential transition remain open gates.
