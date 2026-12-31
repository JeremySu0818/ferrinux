# `setregid` probe — 2026-12-31

Status: bounded initial-namespace `setregid` implementation and live reference
probe. No general credential, user-namespace, exec, LSM/audit, general
user-memory, or runtime/SMP parity is claimed.

## Probe contract

The static init checks root real/effective GID transitions, drops UID privileges,
then observes effective/real GID selection, denied transitions, saved-ID
preservation, two-argument failure atomicity, and a no-op through `getresgid`,
`setfsgid`, `getgid`, and `getegid`. Expected observations are derived from
pinned `kernel/sys.c` `__sys_setregid`; this is not a general namespace or LSM
proof.

`reference.log.gz` and `reference.log.meta.gz` preserve the pinned QEMU 11.1.4
boot. `before-rust.log.gz` and its metadata preserve the same probe on the
pre-implementation Rust image `4b773d9d…`; every `setregid` call returns
`-ENOSYS`. `reference-self-comparison.txt` passes at 1,154 bytes per side, while
`before-comparison.txt` records the expected differential failure.

## Completed verification

- Build job `e24a05cbe961` exited 0 and produced image
  `bc6feb26c4c096ac1a4eb426dab2988947492472ee91637cd167f3d19dd2721c`;
  `build.log.gz`, `build-record.json`, `build-validation.txt`, and `verify.log.gz`
  preserve build and `xtask verify` evidence.
- The final live probe reached `SO-SETREGID:done`; `comparison.txt` reports
  `DIFF-PASS` at 1,154 bytes per side. Raw after-logs are `rust.log.gz` and
  `rust.log.meta.gz`.
- Release tests passed 359 tests in 79 groups with 0 failed and 0 ignored;
  target Clippy passed with the existing 35 warnings. See `release-tests.log.gz`,
  `clippy-target.log.gz`, and `native-validation.txt`.

## Full-gate status

- Workspace job `069f0e6d073d` passed 2,432 tests in 398 result groups with 0
  failed and 0 ignored; `workspace.log.gz` and `workspace-validation.txt` preserve
  the original log and matching input identity.
- Matrix job `bba605391313` passed all 20 `DIFF-PASS` checks; all eight boots
  reached the model on attempt 1 with no retries. `matrix-validation.txt`,
  `matrix-validation.meta`, `matrix-logs.tar.gz`, and `matrix-job.log.gz` preserve
  the result and raw evidence.

## Remaining boundaries

User-namespace creation and ID mapping, exec credential changes,
`prepare_creds`/`set_user`/ucounts (`setreuid` remains open), securebits
variations, LSM/audit effects, general user-memory mappings beyond the init
ELF/stack, deferred reset/IRQ, and general socket/SMP behavior remain open. The
probe does not establish every possible saved-ID selection or non-initial
namespace mapping.
