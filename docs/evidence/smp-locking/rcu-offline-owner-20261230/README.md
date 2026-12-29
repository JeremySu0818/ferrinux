# Production RCU offline owner — 2026-12-30

Base: `87b596b1579f95cf6aed8ffd961bfe414fb51a83`. Pinned Linux:
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` (`v7.3.9`).

## Scope and mismatch

The previous `cpuhp_offline` walk changed only the SLUB online mask and
registered SLUB callbacks. It did not call the production RCU dead-CPU report,
the `CPUHP_RCUTREE_PREP` online-count update, or RCU callback migration. The
integration regression holds a real task reader on CPU1 and queues a real RCU
callback; before the repair, the offline walk left `n_online_cpus=2` instead of
`1` and did not migrate that callback.

## Repair

`rust/mm/slub/src/cpuhp.rs` now provides `CpuhpRcuOwner` and
`cpuhp_offline_with_owner`. `RcuOfflineOwner` holds the real GP machine and
per-CPU bank guards in the established GP-then-bank order, plus the outgoing
task guard. Validation covers task CPU identity and destination bounds before
mutation. The serialized walk now reports the outgoing CPU at
`CPUHP_AP_OFFLINE`, changes its state to `CPUHP_AP_IDLE_DEAD`, and migrates
callbacks to a different online destination before the lower control-CPU
callback range. `rcutree_dead_cpu` remains at `CPUHP_RCUTREE_PREP` with an
underflow check, and the real `slub_cpu_dead` callback runs at its registered
state. The architecture online-mask/IRQ handoff remains a separate boundary.
See `docs/evidence/smp-locking/rcu-offline-ordering-20261230/` for the ordering
and same-owner retry regressions.

Owner construction requires initialized RCU SMP state and a task pool. The
wrapper also rejects an unstarted source or destination and a registry that
already owns the `CPUHP_RCUTREE_PREP` teardown callback, preventing duplicate
count updates. These preconditions are checked before any mask or callback
mutation.

The regression is `offline_owner_preserves_reader_and_migrates_callback` in
`rust/mm/slub/tests/smp_offline_owner.rs`. It also verifies sheaf draining,
callback identity, destination IRQ restoration, and explicit reader unlock.
Negative cases cover uninitialized RCU, an unstarted destination, and a
duplicate RCU-prepare callback.

## Evidence

- `before.log`: the unfixed integration run fails with `left: 2`, `right: 1`
  for `n_online_cpus` and `Exit 101`.
- `workspace.log.gz`: the staged gate after the repair, bound to base
  `87b596b1`, the Linux pin, `cpuhp.rs`, and the new SMP target. It passes
  `2,148` tests with zero ignored cases or failures and ends in `Exit 0`.
- `debug-after.log` and `release-after.log`: complete SLUB runs, each passing
  `386` tests with zero ignored cases or failures.
- Initial owner payload build job `f4c31599bd3b` exited `0`; `payload-build.log`
  and `payload-build-job.json` preserve the result. The image SHA256 is
  `f7dd114e80011d188fd3dd7bc9e922a19fe39dc369e48cd726d6e31f4cc30412`, and
  `payload-verify.log` records a successful `xtask verify`. Matrix job
  `4eb3ec01306b` passed `20/20` with first-attempt boots; `matrix-logs.tar.gz`
  preserves its raw directory. `tooling-after.log` records all 40 tooling tests
  passing.
- `workspace-validation.log.gz`: the validation-hardened staged gate passes
  `2,151` tests, including all three negative owner-validation cases.
  `validation-debug.log` and `validation-release.log` each pass `389` tests.
- Validation payload build job `cf9a9bb8814d` exited `0`;
  `validation-payload-build.log` and `validation-payload-build-job.json`
  preserve the result. The image SHA256 is
  `727b6ec4ae618eda77f2d599de0ad7f37010be556fbf516d3f6709c66f3012c8`, and
  `validation-payload-verify.log` records a successful `xtask verify`. The
  payload has the same 19 warning lines as the prior baseline. Matrix job
  `a42cb5572b13` exited `0` with `pass=20 fail=0`: all eight boots reached the
  model on the first attempt, all 20 comparisons are `DIFF-PASS`, and all eight
  metadata sidecars are present. `validation-matrix-logs.tar.gz` preserves the
  48-entry raw directory (SHA256
  `203a0715a3bdaf6b5fe2d65458c09bcd361d466b96c0c7fa7b790c45ea365ad8`).
  `validation-tooling.log` records all 40 tooling tests passing.

## Remaining gates

This connects the production RCU owner to the real SLUB callback and reader
state; it does not claim a live payload hotplug event. The payload still lacks
a production offline entry point and initialized task-pool/hotplug caller.
Real scheduler/IRQ interleaving, CPU migration/hotplug, and the pre-existing
W+X parity gap remain open. The `smp`, `offline`, `grace`, `task`, `flush`, and
`irq` obligations remain **recheck**.
