# Scoped CPU restoration on callback unwind — 2026-12-30

Base: `6b737a8ebfebbd1edf323e04adbc35576e828a55`. Pinned Linux:
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` (`v7.3.9`).

## Scope and mismatch

`SlubState::with_cpu` is the Rust scoped-CPU wrapper used by the SLUB flush,
RCU-barrier and shared allocation/free callers. Linux disables preemption for
the per-CPU critical sections; the model must not leave its execution-context
owner on the target CPU after the scope ends. The pre-repair wrapper restored
the previous CPU only after a normal callback return. A callback panic bypassed
that restoration.

The distinguishing input starts with `current_cpu = 0`, no held lock and zero
preemption depth, then calls `with_cpu(1, |_| panic!())` and catches the panic.
The pre-repair prediction was `current_cpu = 1`; the required restoration is
`current_cpu = 0`. The neighboring ordinary-return and dual-error cases remain
covered by the existing migration tests.

## Repair

`rust/mm/slub/src/sheaf.rs` now keeps an RAII `CpuRestoreGuard` armed only
while the callback is running. Normal returns retain the existing error-aware
restoration and dual-failure reporting. During unwinding the guard attempts the
same migration back to the previous CPU; if that restoration is blocked, the
error is retained in `restore_error` rather than causing a second panic.

The regression is `migration_restores_previous_cpu_on_callback_unwind` in
`rust/mm/slub/tests/smp_ownership_tests.rs`.

## Evidence

- `probe-before.txt`: the same public-API probe against an isolated export of
  the pre-repair `HEAD`; it exits `101` and observes `current_cpu=1`.
- `probe-after.txt`: the identical probe against the repaired live tree; it
  exits `0` and observes `current_cpu=0`.
- `probe-blocked.txt`: a neighboring callback leaves its sheaf lock held. The
  guard cannot force an ownership violation; it retains
  `Some(CpuMigrationBlocked(1))` and exits `0` without a second panic. This is
  the explicit recovery boundary, not a successful restoration claim.
- Focused regression: from `rust/`,
  `CARGO_BUILD_JOBS=24 cargo test --locked -p slub --test smp_ownership_tests migration_restores_previous_cpu_on_callback_unwind -- --exact`
  passed `1/1`.
- `slub-debug-recovery.log` and `slub-release-recovery.log` each pass `381`
  tests with zero ignored cases and zero failure lines, including the blocked
  owner/retry regression. `slub-clippy-recovery.log`, Clippy with warnings
  denied, and `cargo fmt --check -p slub` pass. The earlier `*-final.log` files
  retain the `ffdbf4d0` profile results.
- `workspace.log.gz`: the required staged gate from the repository root,
  `python3 tools/tests/context.py --exercise docs/evidence/smp-locking/cpu-migration-unwind-20261230/workspace.log.gz`.
  Its header binds the base, Linux pin and both staged Rust inputs. The raw log
  has 364 result lines, 2,142 passes, zero ignored cases and zero failure
  lines, and ends in `Exit 0`.
- `workspace-recovery.log.gz`: the fresh staged gate after adding the blocked
  owner/retry regression. It binds `ffdbf4d0`, the Linux pin and the updated
  SMP test blob; it passes `2,143` tests with zero ignored cases or failures
  and ends in `Exit 0`.

Payload build job `3ee3676cb86c` exited `0`; its raw log and job receipt are
`payload-build.log` and `payload-build-job.json`. The resulting image SHA256 is
`f80fec1361326379f767b3d7225210b31596f6689bc87df3aee208d0d4386b62`, and
`cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin` exited `0`
(`payload-verify.log`). The payload warning-line comparison against
`docs/evidence/main-integration-20261230/payload.log.gz` found the same 19
warning lines and no current-only or baseline-only lines; image sizes and ABI
header fields are unchanged. Matrix job `b17f6de50e00` exited `0` with
`pass=20 fail=0`: all 20 comparisons are `DIFF-PASS`, all eight metadata
sidecars are present, and seven boots reached the model on attempt one. The
`reg256` first attempt hit the documented `pit-fail` condition and timed out;
its retry reached the init completion marker. `payload-matrix.log` and
`payload-matrix-job.json` record the result; `matrix-logs.tar.gz` preserves the
50-entry raw directory (SHA256
`63ed56fa94443c5321ba9ce8764cac2533884a11639136b92c998ed7561e7e35`). The
workspace and boot results are not live-SMP or hotplug claims.

## Remaining gates

The `smp` obligation remains **recheck**. Real scheduler execution, IRQ
interleaving, lock ordering under live contention, CPU migration/hotplug,
general RCU concurrency and the other non-pair reader/ownership cases remain
open. This increment does not close `workers`, `offline`, `flush`, `grace` or
any dependent obligation.

The boot logs also retain the already documented `initmem` W+X verdict:
`docs/evidence/initmem/README.md` records the real failed scan and why the
upstream `passed` result is not earned. The prior conditions matrix reports the
same 1,295 pages. This is a pre-existing parity gap outside the 20 comparison
windows, not a new regression and not a full-boot-equivalence claim.
