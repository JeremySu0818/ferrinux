# CPUHP transition guard on callback unwind — 2026-12-30

Base: `2da2add23cea954103111930605300a94f0743b0`. Pinned Linux:
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` (`v7.3.9`).

## Scope and mismatch

The CPUHP offline, BP-up, targeted-up, AP-STARTING, and AP-online entry points
set `transition_active` before invoking registered callbacks and cleared it only
on an ordinary return. A callback panic bypassed that reset, leaving every
subsequent transition rejected with `CpuhpTransitionActive`.

The distinguishing input registers a teardown/startup callback which panics on
its first invocation. After catching the panic and repairing the interrupted
fixture, a second offline or BP-up transition must be allowed to run. Before
the repair, the retry returned `CpuhpTransitionActive` instead of completing.

## Repair

`rust/mm/slub/src/cpuhp.rs` now uses a private RAII `CpuhpTransitionGuard` for
all five transition entry points. Its `Drop` clears `transition_active` on
normal errors and unwinding alike. Partial callback state is not hidden or
rewound; callers must diagnose and repair that state before retrying, as the
regressions do explicitly.

The regressions are `cpuhp_offline_unwind_releases_transition_and_allows_retry`
and `cpuhp_up_unwind_releases_transition_and_allows_retry` in
`rust/mm/slub/tests/flush_tests.rs`.

## Evidence

- `before.log`: both new regressions against the unfixed code; the run ends
  with `6 passed; 2 failed` and `Exit 101`, including the
  `CpuhpTransitionActive` retry failure.
- `workspace.log.gz`: the staged gate after the repair, bound to base
  `2da2add2`, the Linux pin, `cpuhp.rs`, and `flush_tests.rs`. It passes
  `2,147` tests with zero ignored cases or failures and ends in `Exit 0`.
- `debug-after.log` and `release-after.log`: complete SLUB runs, each passing
  `385` tests with zero ignored cases or failures.
- Payload build job `e3bd4a28742d` exited `0`; `payload-build.log` and
  `payload-build-job.json` preserve the result. The image SHA256 is
  `8158249127d070b72a66ab33370a2c135aedfcf7f516cf5b95815146316cb68d`, and
  `payload-verify.log` records a successful `xtask verify`. The payload has the
  same 19 warning lines as the prior baseline. Matrix job `034f52487c2a`
  exited `0` with `pass=20 fail=0`: all eight boots reached the model on the
  first attempt, all 20 comparisons are `DIFF-PASS`, and all eight metadata
  sidecars are present. `matrix-logs.tar.gz` preserves the 48-entry raw
  directory (SHA256
  `7b9154e11cb12db529383dce2a8b6600b9c42df884eb47d8ebce8a563a87355d`).
  `tooling-after.log` records all 40 tooling tests passing.

## Remaining gates

The `smp`, `offline`, `flush`, and `irq` obligations remain **recheck**. The
production RCU offline owner, outgoing-reader lifetime, callback migration,
real scheduler/IRQ interleaving, and live CPU hotplug remain separate work.
The pre-existing W+X parity gap documented in `docs/evidence/initmem/` is
unchanged. This increment does not close any dependent obligation.
