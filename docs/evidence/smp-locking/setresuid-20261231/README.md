# `setresuid` transition probe — 2026-12-31

Status: pinned-reference and pre-implementation control evidence; the Rust
implementation is under target verification. No general credential,
user-namespace, `setresgid`, `getres*`, LSM/audit, or runtime/SMP parity is claimed.

## Probe contract

The static init performs `setresuid(0,100,200)`, checks effective-capability loss
through `SO_PRIORITY`, restores effective UID 0, drops to `(100,200,300)`, and
then exercises saved-ID selection, real/effective/saved permission denials,
no-op requests, and failure preservation.  The expected reference observations
are derived from pinned `kernel/sys.c` `__sys_setresuid` and
`security/commoncap.c` `cap_emulate_setxuid`.

`reference.log.gz` and `reference.log.meta.gz` preserve the pinned QEMU 11.1.4
boot. `before-rust.log.gz` and its metadata preserve the same probe on the
pre-implementation Rust image `47226dac…`; every `setresuid` call returns
`-ENOSYS` and the credential remains at root. `reference-self-comparison.txt`
passes at 576 bytes per side, while `before-comparison.txt` records the expected
differential failure.

## Final verification

- Build job `41a1f53a92fe` exited 0 and produced image
  `05f9c2cb202a420b441b2cb6eaaf9bb1fe8c78204c2891b9c0765be34ebb4af5`;
  `build.log.gz`, `build-record.json`, and `verify.log.gz` preserve build and
  `xtask verify` evidence.
- The final live probe reached `SO-SETRESUID:done`; `comparison.txt` reports
  `DIFF-PASS` at 576 bytes per side. Raw after-logs are `rust.log.gz` and
  `rust.log.meta.gz`.
- Workspace job `0fc4be57ff44` passed 2,426 tests in 398 result groups with
  0 failed and 0 ignored (`workspace.log.gz`).
- Matrix job `229bfd8e21c5` passed 20/20 `DIFF-PASS` checks; all eight boots
  reached the model on attempt 1 with no retries (`matrix-validation.txt`).
- Release tests and target Clippy pass; `release-tests.log.gz` and
  `clippy-target.log.gz` preserve the native checks.

## Remaining boundaries

`setresgid`, `getresuid`/`getresgid`, user-namespace creation and ID mapping,
exec credential changes, `prepare_creds`/`set_user`/ucounts, securebits variations,
LSM/audit effects, and general socket/SMP behavior remain open.
