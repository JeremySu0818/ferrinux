# `getresuid`/`getresgid` probe — 2026-12-31

Status: bounded initial-namespace `getresuid`/`getresgid` implementation and
corrected live reference probe. No general credential, user-namespace, exec,
LSM/audit, general user-memory, or runtime/SMP parity is claimed.

## Probe contract

The static init sets GIDs while still root, then sets UIDs and verifies successful
real/effective/saved output for both ID types. It faults the first, second, and
third output pointers independently and checks the return code and exact partial
writes. Expected observations are derived from pinned `kernel/sys.c`
`getresuid`/`getresgid` and their ordered `put_user` sequences.

`reference.log.gz` and `reference.log.meta.gz` preserve the corrected QEMU 11.1.4
boot. `before-rust.log.gz` and its metadata preserve the same probe on the
pre-implementation Rust image `53ab2b19…`; every `getres*` call returns
`-ENOSYS`. `reference-self-comparison.txt` passes at 656 bytes per side, while
`before-comparison.txt` records the expected differential failure.

The first probe dropped UID capabilities before `setresgid`, incorrectly making
the GID transition fail. Its source, initramfs, and raw logs are retained under
`superseded/v1/`; it is not parity evidence.

## Final verification

- Build job `9c1cbe9b74e6` exited 0 and produced image
  `3aab7e189bf316f2f0d4414c1b8c963fb617b2d321c2ea18342b3e5cb96cdd4d`;
  `build.log.gz`, `build-record.json`, and `verify.log.gz` preserve build and
  `xtask verify` evidence.
- The final live probe reached `SO-GETRES:done`; `comparison.txt` reports
  `DIFF-PASS` at 656 bytes per side. Raw after-logs are `rust.log.gz` and
  `rust.log.meta.gz`.
- Workspace job `fb1d4986778d` passed 2,429 tests in 398 result groups with
  0 failed and 0 ignored (`workspace.log.gz`).
- Matrix job `0dc3023e25a9` passed 20/20 `DIFF-PASS` checks; all eight boots
  reached the model on attempt 1 with no retries (`matrix-validation.txt`).
- Release tests and target Clippy pass; `release-tests.log.gz` and
  `clippy-target.log.gz` preserve the native checks.

## Remaining boundaries

User-namespace creation and ID mapping, exec credential changes,
`prepare_creds`/`set_user`/ucounts, securebits variations, LSM/audit effects,
general user-memory mappings beyond the init ELF/stack, and general socket/SMP
behavior remain open.
