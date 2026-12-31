# `setresgid` transition probe — 2026-12-31

Status: bounded initial-namespace `setresgid` implementation and corrected live
reference probe. No general credential, user-namespace, `getres*`, LSM/audit, or
runtime/SMP parity is claimed.

## Probe contract

The static init performs root GID split/restore/drop transitions and checks that
`SO_PRIORITY` remains permitted, then drops UID to 1000 and verifies that the
capability is lost. It next exercises saved-GID selection, real/effective/saved
permission denials, no-op requests, and failure preservation. Expected observations
are derived from pinned `kernel/sys.c` `__sys_setresgid`; UID capability fixup is
not applied to GID-only transitions.

`reference.log.gz` and `reference.log.meta.gz` preserve the corrected QEMU 11.1.4
boot. `before-rust.log.gz` and its metadata preserve the same probe on the
pre-implementation Rust image `05f9c2cb…`; every `setresgid` call returns
`-ENOSYS`. `reference-self-comparison.txt` passes at 673 bytes per side, while
`before-comparison.txt` records the expected differential failure.

The first probe incorrectly kept UID 0 and therefore did not test unprivileged
denials. Its source, initramfs, and raw logs are retained under `superseded/v1/`;
it is not parity evidence.

## Final verification

- Build job `1915797ece7b` exited 0 and produced image
  `53ab2b19dd08176691ad25a2810f0e38b088ec5a69c4b64cb4be4b74ccae5c5a`;
  `build.log.gz`, `build-record.json`, and `verify.log.gz` preserve build and
  `xtask verify` evidence.
- The final live probe reached `SO-SETRESGID:done`; `comparison.txt` reports
  `DIFF-PASS` at 673 bytes per side. Raw after-logs are `rust.log.gz` and
  `rust.log.meta.gz`.
- Workspace job `f49337b84728` passed 2,427 tests in 398 result groups with
  0 failed and 0 ignored (`workspace.log.gz`).
- Matrix job `713a4fa2cc00` passed 20/20 `DIFF-PASS` checks. `flag256`
  attempt 2 succeeded after a preserved 180-second PIT-calibration failure;
  all other boots reached the model on attempt 1 (`matrix-validation.txt`).
- Release tests and target Clippy pass; `release-tests.log.gz` and
  `clippy-target.log.gz` preserve the native checks.

## Remaining boundaries

`getresuid`/`getresgid`, user-namespace creation and ID mapping, exec credential
changes, `prepare_creds`/`set_user`/ucounts, securebits variations, LSM/audit
effects, and general socket/SMP behavior remain open.
