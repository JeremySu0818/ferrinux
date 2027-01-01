# Live IRQ-disabled CPU migration regression — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`962409f72d19c44ca4ca6fceac1587732dd26cd7`. The active `smp` obligation
remains **recheck**.

## Contract and counterexample

Pinned `preemptible()` requires both zero preemption count and enabled
interrupts (`include/linux/preempt.h:253`). `preempt_schedule()` returns
without scheduling when that predicate is false (`kernel/sched/core.c:7516-7524`).
Thus a live CPU with interrupts disabled, no owned lock, and zero preemption
depth is not a valid preemption-driven migration context.

The Rust `SlubState::migrate_to` previously checked preemption depth and lock
ownership but not the live CPU's IRQ word. Distinguishing input: CPU 0 is
online, interrupts are disabled, and no lock is held. The required result is
`CpuMigrationBlocked(0)` with `current_cpu == 0` and the saved IRQ state
unchanged. Restoring interrupts must permit the neighboring migration control.

A second, necessary boundary is an offline CPU. The offline-owner model
intentionally leaves the outgoing CPU's IRQ word disabled after death
(`rust/mm/slub/src/cpuhp.rs:284-285,711`) so callback handoff can finish. The
IRQ predicate therefore applies only while `cpu_online[current]` is true; it
must not block offline callback migration. The first broad predicate failed
`migrated_pending_callback_waits_for_destination_grace_period` and
`migrated_higher_generation_source_drains_without_stall`; both debug and release
failure logs are preserved as `broad-guard-*.log` before the live-only repair.

The red regression is preserved in `before.log`: the old implementation
returned `Ok(())` instead of `Err(CpuMigrationBlocked(0))`.

## Repair

`rust/mm/slub/src/sheaf.rs` adds the live-online IRQ predicate to the existing
migration guard. It does not alter lock ownership, current CPU, preemption
depth, or saved IRQ state on rejection. The new regression is
`migration_rejects_irq_disabled_context_without_a_lock` in
`rust/mm/slub/tests/smp_ownership_tests.rs`; it also checks the IRQ-restored
control. Existing offline-owner tests cover the offline exception.

## Completed checks

From `rust/`, with `CARGO_BUILD_JOBS=24`:

- Full SLUB debug: **419 passed, 0 failed, 0 ignored** (`slub-debug.log`).
- Full SLUB release: **419 passed, 0 failed, 0 ignored** (`slub-release.log`).
- All 15 `smp_offline_owner` tests pass, including both tests that failed with
  the first, overly broad IRQ predicate.
- `cargo fmt --check -p slub` and `cargo clippy --locked -p slub --all-targets`
  pass.
- Staged workspace exercise (`workspace.log.gz`): **2,684 passed, 0 failed,
  0 ignored** across 426 targets. Its header records base `962409f72d…`, the
  pin, and both staged object IDs.
- Full release workspace job `97a646c280ff` exited 0 with **2,684 passed,
  0 failed, 0 ignored** across 426 targets (`workspace-release.log`).

Payload build job `aa432a0442e9` exited 0. The exact image is
`dist/ferrinux-mb1-x86_64.bin`, SHA256
`8726ca317f8c6cc3588e43d8e94d3540eaa52dcf0dd6d57acfa6247e1a9caef2`;
`xtask verify` passed (`build.log`, `verify.log`, and
`dist/build-record-migration-irq-disabled-20270101.json`). Initial Q35 matrix
job `18475c62bae2` exited 1 with **16/20** checks passing: flag256 timed out
before kernel output and its four comparisons failed, while the other 16
passed. The complete attempt is preserved in `matrix-attempt1/` and
`matrix-attempt1-job.json`. Focused reproduction job `c77e2f6a17a8` exited 0
with 390 lines, QEMU exit 99, and all four specialized `DIFF-PASS` results
(`repro1-*`). Fresh full-matrix job `d27e20b4c4f4` exited 0 with **20/20**
checks passing; all eight boots reached the model on attempt 1. Raw comparisons,
logs, metadata, and the job receipt are preserved in `matrix-retry1/`,
`matrix-retry1.log`, and `matrix-retry1-job.json`. The initial failed attempt
remains preserved and is not counted as a pass.

## Remaining gaps

This is a host-model migration guard, not proof of real scheduler migration,
IRQ interleaving, CPU hotplug, or a matched pinned-Linux differential. The
offline callback path and all other `smp`, RCU, IRQ, worker, and per-CPU storage
obligations remain open.
