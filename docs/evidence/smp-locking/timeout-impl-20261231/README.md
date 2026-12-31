# Netlink socket timeout ABI and producer — 2026-12-31

Status: bounded native x86_64 timeout implementation verified against the
pinned reference probe. This is not a claim of general socket, scheduler,
PID-namespace, deferred-printk, or SMP parity.

## Implemented contract

- Old/new `SO_RCVTIMEO` and `SO_SNDTIMEO` use the native two-signed-64-bit
  record, with `MAX_SCHEDULE_TIMEOUT` initialization and get conversion.
- Set validates microseconds before publication, stores zero for negative
  seconds, converts positive values with rounded-up microseconds, and clamps
  the pinned threshold.
- Get copies only the caller-requested prefix, clamps overlong records to 16
  bytes, and preserves the `SOL_SOCKET` data-fault/length ordering.
- Negative-second warnings use the integrated current init task's actual comm
  and PID, the live jiffies counter, and persistent `net_ratelimit_state` with
  burst/interval and atomic trylock/token transitions. The identity is read
  only after a permitted rate-limit result.

## Final verification

- Build job `ffb18d81f682` exited 0 and produced image
  `b09ff265d51a8adb40d8397d4eaecda3274c1fe7f07481a88affbf15df8a64b8`.
  `ordering-build.log.gz`, `ordering-build-record.json`, and
  `ordering-build-validation.*` preserve the input review.
  `ordering-verify.log.gz` records successful `xtask verify`;
  `ordering-clippy-target.log.gz` records target Clippy exit 0 with the existing
  payload warning baseline.
- The reference probe completed with `DIFF-PASS` at **1,114 bytes per side**
  (`ordering-comparison.txt`). Independent review found exactly three identical
  `sock_set_timeout` `init`/PID-1 messages on both sides
  (`ordering-warning-validation.*`). Raw logs are `ordering-rust.log.gz` and
  `ordering-rust.log.meta.gz`.
- The final staged workspace exercise passed **2,417 tests** with exact input
  identities (`workspace-ordering.log.gz` and
  `workspace-ordering-validation.*`).
- Final matrix job `8fb21c508f2f` passed **20/20 DIFF-PASS**, with eight final
  logs and one attempt per boot (`ordering-matrix-logs.tar.gz` and
  `ordering-matrix-validation.*`).

Earlier build and workspace artifacts are retained as historical iterations;
the `ordering-*` files and `workspace-ordering-*` files are the final candidate
record.

## Remaining boundaries

Deferred `printk_deferred` reset-count console ordering, IRQ-save/trylock
behavior under contention, live interval-reset suppression, general scheduler
and PID namespaces, credentials, and other socket families remain open. No
hard-coded timeout result or general socket/sysfs parity is claimed.
