# Deferred-delivery cleanup guard repair

## Finding

`DeliveryCleanup::drop` acquired and released the `SharedSlub` read guard in
separate scopes. A whole-state writer could therefore enter between
`finish_irq_work` and restoration of the saved IRQ word, even though the active
delivery owner was still responsible for that restoration. The owner is
`SharedSlub`/`DeferredWork`; the required transition is IRQ-work completion,
IRQ restoration, then delivery-owner release without an intervening writer.

The distinguishing input is a queued deferred object with interrupts initially
enabled. At the cleanup handoff, a competing writer can observe interrupts still
disabled before the owner restores them.

## Repair

Hold one `SharedSlub` read guard across re-arm, IRQ-work completion, IRQ
restoration, and delivery-owner release. The queue's own lock and atomic IRQ
word retain their existing roles. The test-only handoff hook is compiled only
under `cfg(test)`; it does not add a production callback or fixture assertion.

## Regression evidence

- `before.log` and `before.receipt`: the new regression failed on the original
  two-scope cleanup with exit 101 and the observation `a whole-state writer
  entered between IRQ cleanup phases`.
- `after.log`: the same regression passes after the guard-scope repair.
- `source-index.txt` identifies the staged Rust input snapshot.
- `integration-only-debug.log` and `integration-only-release.log` preserve jobs
  `0b19d6a9e222` and `dd291c319ac2`: each exited 0 with 421 integration tests,
  but neither raw log contains `src/lib.rs` or the new regression because
  `rust/mm/slub/Cargo.toml` has `[lib] test = false`. These are not complete
  SLUB-suite proof and are not acknowledged as such.
- Complete-target jobs `507a0cc582bd` (debug) and `7cf4f27d64ab` (release)
  exited 0 with explicit `--lib --tests`: each ran 33 targets (the library
  target plus 32 integration targets), 427 tests passed, and 0 failed or were
  ignored. The new regression appears and passes in both profiles. Separate
  doc-test runs passed with zero tests. `audit.log` checks every target and
  result line, normalized debug/release equality, receipts, and source identity.

## Formatted candidate gates

- Formatted complete SLUB jobs `222e65b6bd38` (debug) and `665e52e1cea1`
  (release) each passed 427 tests across 33 targets, including the new
  regression; separate doc-test runs passed with zero tests. `formatted-debug.log`,
  `formatted-release.log`, and `audit.log` preserve the target and result audit.
- Formatted workspace debug job `6982c8f80924` and release job `c79d22000374`
  each passed 2759 tests across 442 result lines with zero failures. Their
  normalized target multisets and result sequences match exactly. Both embedded
  HEAD `97ad55df…`, the pinned Linux revision, and formatted snapshot
  `03d452f2…`; the original logs are `workspace-debug.log.gz` and
  `workspace-release.log`.
- `cargo fmt --check -p slub` and `cargo clippy --locked -p slub --all-targets`
  pass on the formatted candidate; receipts are `fmt.log` and `clippy.log`.
- The related `irq-work` crate also passes four tests in each profile
  (`irq-work-debug.log` and `irq-work-release.log`). The `percpu` crate passes
  37 tests in each profile (`percpu-debug.log` and `percpu-release.log`), and
  the focused deferred-delivery target passes 47 tests in each profile
  (`defer-tests-debug.log` and `defer-tests-release.log`).
- Payload build job `bec488e7d24a` exited `0`; its raw log records a byte-exact
  image round-trip. Image `05dd7a77fe775b551bb6b940d69c5def1a9b69183d9cd560800c0315591d139a`
  and payload `ce218eb81a31ac7b2f3e628d226845fda6d43eb0d890376baa261b7fd7d52aca`
  match `payload-build-record.json`. Image verification job `e9b704b7c455`
  exited `0` with the expected header fields; the immutable image hash and
  formatted source identity match. Fresh full matrix job `40c4f645ffde` exited
  `1` with 17/20 comparisons passing (`reg2048` timeout and two `flag4096`
  truncated-capture failures). See `matrix-diagnostic.md` and `matrix-failed/`;
  a fresh full rerun is required.

## Final full matrix

- Job `1e8bcb7a2b37` exited `0` with 20/20 comparisons `DIFF-PASS` and all eight
  boots completing on attempt 1. QEMU logs were directed to `/tmp/opencode/qemu-logs`;
  `matrix-final/` and `matrix-final-audit.log` preserve the complete raw evidence
  and independent replay. This closes the full boot-matrix gate for the formatted
  candidate, not the broader SMP/RCU/scheduler, NPROC, legacy IO, or other
  subsystem obligations.

## Full-matrix failures

- Initial matrix `40c4f645ffde` failed 17/20: `reg2048` timed out and two
  `flag4096` checks lacked a complete serial window.
- First retry `1642a61f6a3e` failed 18/20: `flag512` had a truncated serial
  capture; the other 18 comparisons passed.
- Second retry `7539d6ab8b10` failed 15/20: both regular and meminfo 512 MiB
  boots timed out before kernel output. The other six boots completed and the
  other 15 comparisons passed. See `matrix-retry2-failed/` and
  `matrix-retry2-failed-audit.log`.
- Focused current and previous-image regular and meminfo reproductions passed
  with complete logs and `DIFF-PASS` checks. These support a transient stall
  but do not close the full matrix gate.

## Snapshot invalidation

Rustfmt subsequently changed only the new test code's formatting. The earlier
complete-target and workspace receipts therefore describe snapshot
`941cd80f…`, not the formatted candidate `03d452f2…`. `workspace-debug-pre-format.log.gz`,
`workspace-release-pre-format.log`, `audit-pre-format.log`, and
`pre-format.receipt` preserve that history. Release workspace job
`4c0193a17f04` exited `90` when it detected the input change; its raw tests had
passed on the old snapshot and are not final verification. Fresh formatted
SLUB and workspace gates are required.

The test-only handoff hook is excluded from the payload. A caller audit found
no `SharedSlub` references under `rust/arch/x86`; the changed wrapper is not an
early-x86 producer in the current tree. This repair does not close real
SMP/RCU/scheduler behavior, NPROC geometry, legacy IO producers, or the other
open subsystem obligations.
