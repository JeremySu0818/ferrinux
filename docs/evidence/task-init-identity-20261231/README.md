# Userspace init identity — 2026-12-31

Status: bounded task-identity work, not a general scheduler, PID-namespace,
credential, or timeout parity claim.

## Preserved launch failure

Job `5fd29397054e` failed before compilation because a Rust-only snapshot did
not contain the root xtask workspace. `launch-error.log.gz` and
`launch-error.txt` preserve the raw error and its `matches_index=true` review;
the job was acknowledged only after that review.

## Integrated-current verification

Live build job `286756bdf8da` exited 0 and produced image
`a023da74237b63485ae050405b0a510628d43184ffb317ce6bedafebfa62108d`.
`current-build.log.gz`, `current-build-record.json`, and
`current-build-validation.*` preserve the raw result and input review. The
staged Rust inputs were the x86 payload, task library, and identity regressions;
no unstaged Rust diff was present.

`current-verify.log.gz` records successful `xtask verify`. The pinned QEMU
11.1.4 boot in `current-boot.log.gz` reached `RAN-TO-END` with the completion
sentinel and no model panic; `current-boot.log.meta.gz` preserves its conditions.

Integrated workspace job `b3dd90c1d4a4` passed 2,411 tests with zero failures or
ignored cases. `current-workspace.log.gz` and `current-workspace-validation.*`
preserve that result. The staged-input exercise in `exercise.log.gz` also passed
2,411 tests with exact input identities; `exercise-validation.*` records its
review. See `docs/inventory/obligations/live-init-identity.md` for the remaining
scheduler, PID-namespace, credential, and timeout boundaries.
