# Socket priority/debug credentials — 2026-12-31

Status: bounded initial-credential and socket-option implementation verified
against the pinned reference probe. General credential transitions, user
namespaces, LSM/audit effects, and unprivileged live parity remain open.

## Implemented contract

- Reuse `fs_core::permission::Cred` with an explicit initial `UserNamespace`
  and a root init credential containing all valid capability bits.
- `SO_PRIORITY` accepts signed values 0..6 without a capability check, then
  falls back to `CAP_NET_RAW`/`CAP_NET_ADMIN` in the socket namespace. Allowed
  values are stored as `u32`, preserving privileged negative bit patterns.
- `SO_DEBUG` enables only with `CAP_NET_ADMIN` in the initial namespace and
  returns `-EACCES` otherwise; zero clears for any credential.
- UID/GID syscall responses use the same sink-provided credential producer
  instead of hard-coded constants. Unmodeled namespaces/capabilities fail
  closed.

## Verification

- Build job `f937efbd0e5a` exited 0 and produced image
  `e0a8dabfe2247e3d934b1b787874d20a4230e53a770b0858f9070ced43a62c51`;
  `build.log.gz`, `build-record.json`, and `build-validation.*` preserve the
  input review. `xtask verify` passed (`verify.log.gz`), and target Clippy exited
  0 with the existing payload warning baseline (`clippy-target.log.gz`).
- The reference and Rust probes completed with `DIFF-PASS` at **1,008 bytes per
  side** (`comparison.txt`). Raw logs and metadata are `reference.log.gz` and
  `rust.log.gz`; the probe source and initramfs are preserved.
- Debug and release tests pass for net-core, fs-core, and kernel-syscall,
  including root/unprivileged credential controls and nonzero sink IDs.
- The staged workspace exercise passed **2,422 tests** with exact input
  identities (`workspace.log.gz` and `workspace-validation.*`).
- A matching reference `reg512` control boot passed and is preserved as
  `reference-reg512.log.gz` with metadata. Matrix job `5488761a76d0` passed
  **20/20 DIFF-PASS**: `reg512` reached the model on attempt 2 after a preserved
  PIT-calibration failure; all other boots reached it on attempt 1.
  `matrix-validation.*` and `matrix-logs.tar.gz` preserve the retry-aware
  validation.

## Remaining boundaries

A real unprivileged current-task/credential transition, user-namespace
creation/mapping, exec credential changes, LSM/capability audit side effects,
and general socket families remain open. No unconditional privilege rule or
live unprivileged parity is claimed.
