# `setfsuid`/`setfsgid` probe — 2026-12-31

Status: bounded initial-namespace `setfsuid`/`setfsgid` implementation and live
reference probe. No general credential, user-namespace, exec, LSM/audit, general
user-memory, or runtime/SMP parity is claimed.

## Probe contract

The static init checks previous-ID returns for root filesystem-ID drop/restore,
then sets GIDs before UIDs so the subsequent unprivileged transitions have
 distinct real/effective/saved/filesystem IDs. It checks saved, real, and
effective selection, denial, and invalid-ID preservation for both ID types.
Expected observations are derived from pinned `kernel/sys.c`
`__sys_setfsuid`/`__sys_setfsgid` and `security/commoncap.c` `LSM_SETID_FS`.

`reference.log.gz` and `reference.log.meta.gz` preserve the pinned QEMU 11.1.4
boot. `before-rust.log.gz` and its metadata preserve the same probe on the
pre-implementation Rust image `3aab7e18…`; every `setfs*` call returns
`-ENOSYS`. `reference-self-comparison.txt` passes at 310 bytes per side, while
`before-comparison.txt` records the expected differential failure.

## Final verification

- Build job `7b67227154cc` exited 0 and produced image
  `4b773d9d3589a91e12c52c49a663e39d14b9dd587a1e441cce5ee7dfb7b6b869`;
  `build.log.gz`, `build-record.json`, and `verify.log.gz` preserve build and
  `xtask verify` evidence.
- The final live probe reached `SO-SETFS:done`; `comparison.txt` reports
  `DIFF-PASS` at 310 bytes per side. Raw after-logs are `rust.log.gz` and
  `rust.log.meta.gz`.
- Workspace job `a49d06f7e702` passed 2,431 tests in 398 result groups with
  0 failed and 0 ignored (`workspace.log.gz`).
- Matrix job `6f08d18eec52` passed 20/20 `DIFF-PASS` checks; all eight boots
  reached the model on attempt 1 with no retries (`matrix-validation.txt`).
- Release tests and target Clippy pass; `release-tests.log.gz` and
  `clippy-target.log.gz` preserve the native checks.

## Remaining boundaries

User-namespace creation and ID mapping, exec credential changes,
`prepare_creds`/`set_user`/ucounts, securebits variations, LSM/audit effects,
general user-memory mappings beyond the init ELF/stack, deferred reset/IRQ, and
general socket/SMP behavior remain open.
