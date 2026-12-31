# Credential transition probe — 2026-12-31

Status: bounded initial-namespace `setuid`/`setgid` implementation and live
reference probe. No general credential, user-namespace, exec, LSM/audit, or
runtime/SMP parity is claimed.

## Implemented contract

- The task crate owns per-task real/effective/saved/filesystem IDs and
  permitted/effective/ambient capabilities. Only the published init task gets
  `init_cred`; other task slots fail closed.
- `setuid`/`setgid` validate before a guarded copy-then-commit transition.
  Unprivileged callers may select only real or saved IDs; failures preserve the
  old credential. The UID capability fixup clears privileges on a root-to-nonroot
  drop and restores effective capabilities from the permitted set when appropriate.
- `geteuid`/`getegid` use the effective IDs, and socket priority/debug checks use
  the same current credential producer.

## Final candidate verification

- Build job `6fb42a5396a6` exited 0 and produced image
  `47226dac9a0bf0a702cb54b09b5b348a5f01967aaceed5f8c61ef2ddac35888a`;
  `final-build.log.gz`, `final-build-record.json`, and `final-verify.log.gz`
  preserve the build and `xtask verify` result.
- The final live probe reached `SO-SETUID:done` and `final-comparison.txt`
  reports `DIFF-PASS` at 1,318 bytes per side. Raw logs and metadata are
  `final-rust.log.gz` and `final-rust.log.meta.gz`.
- Final workspace job `d3b035ddc46e` passed 2,425 tests in 398 result groups
  with exact staged-input identities (`final-workspace.log.gz`).
- Final matrix job `11194caf3941` passed 20/20 `DIFF-PASS` checks. `reg256`
  attempt 2 succeeded after a preserved 180-second PIT-calibration failure;
  all other boots reached the model on attempt 1.
- Focused debug/release tests and target Clippy pass; the payload retains its
  existing warning baseline. The host-only payload Clippy panic-unwind error is
  not used as a target gate.

## Superseded candidate and remaining boundaries

The unprefixed `build.*`, `rust.log.*`, `workspace.log.gz`, `comparison.txt`, and
`matrix-*` files preserve the first candidate image `c5a933db…`; they are not the
final candidate evidence. User-namespace creation/mapping, exec and `setres*`
transitions, `prepare_creds`/`set_user`/ucounts, securebits variations, LSM/audit
effects, and general socket/SMP behavior remain open.
