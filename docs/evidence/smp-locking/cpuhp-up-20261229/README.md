# Control-CPU up callbacks and rollback — 2026-12-29

Base implementation: `38465afad6374797c6212311fd8ce8466f042ab3`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Status: partial `smp`/`offline`/`flush` recovery. This is the control-CPU/BP
callback walk, not a complete x86 online transition or live hotplug proof.

## Contract and boundary

The pinned `cpuhp_next_state` advances the state before invoking a callback and
skips empty steps (`kernel/cpu.c:935-958`). `cpuhp_up_callbacks` invokes the
increasing startup range and, on error, resets the state and invokes teardown
callbacks back to the previous state (`kernel/cpu.c:1021-1038`). `_cpu_up`
limits its direct control-CPU walk to `CPUHP_BRINGUP_CPU` (`:1616-1678`).
The x86 AP path is deliberately separate: `notify_cpu_starting` caps its
no-fail walk at `CPUHP_AP_ONLINE` (`:1576-1588`), and `start_secondary` publishes
`cpu_online` only after `ap_starting`, TSC/calibration, and the vector lock
(`arch/x86/kernel/smpboot.c:194-208`, `:282-312`). The pinned configuration has
`CONFIG_HOTPLUG_SPLIT_STARTUP=y` and `CONFIG_HOTPLUG_PARALLEL=y`.

A compiled probe of the unmodified enum gives `CPUHP_BRINGUP_CPU=83`,
`CPUHP_AP_IDLE_DEAD=84`, `CPUHP_AP_ONLINE=141`, `CPUHP_TEARDOWN_CPU=142`,
`CPUHP_AP_ONLINE_IDLE=143`, and `CPUHP_ONLINE=235`; see `enum-probe.c` and
`enum-probe.txt`. The SLUB startup/teardown callbacks are `slub_cpu_setup` and
`slub_cpu_dead` (`mm/slub.c:4206-4266`), registered at `CPUHP_SLUB_DEAD`
(`mm/slub.c:8796-8797`).

The Rust tree had an offline down walk and a separate offline rollback loop,
but no control-CPU up-range producer. The new `cpuhp_up_callbacks` implements
that BP-bounded operation and shares `invoke_up_range` with the existing offline
rollback caller. It never writes `cpu_online`; AP STARTING/online phases, RCU
publication, and architecture online-mask updates remain separate work.

## Distinguishing inputs and predictions

1. From `CPUHP_OFFLINE`, successful startups at 6 and 10 must be observed in
   that order, finish at `CPUHP_BRINGUP_CPU` (83), and leave `cpu_online` false.
   A second call at the reached target must not repeat callbacks.
2. If startup 10 fails, teardown 6 runs with the state decremented to 5, the
   final state returns to `CPUHP_OFFLINE`, the online bit stays false, and the
   original error is retained. A retry must run the startup walk again and
   clear the retained errors after success.
3. From state 5, if startup 10 fails and teardown 8 also fails, rollback must
   stop at state 7, retain both errors, and not call the teardown-6 control.
   This distinguishes stop-on-rollback-error from a walk that incorrectly
   continues or reruns the failed startup.
4. An AP target (84) is rejected without callback effects. A current state
   already beyond the BP target is a no-op. Invalid CPUs and nested transitions
   are rejected without corrupting transition state.
5. The existing offline rollback case starts at `CPUHP_ONLINE` (235), fails the
   teardown at `CPUHP_SLUB_DEAD` (10), and fails the startup at 11. The pinned
   rollback stops at state 11 rather than continuing to 235. The pre-fix Rust
   regression observed 235; `offline-rollback-before.log.gz` preserves that
   failure and `offline-rollback-after.log.gz` preserves the corrected result.
   `UpRangeMode::Stop` now shares the increasing-state walker without starting
   another rollback, while retaining both errors.

Before implementation, the new test failed to compile with
`unresolved import slub::cpuhp::cpuhp_online`; `before-missing-api.log.gz`
preserves that missing-producer reproduction. The final API is deliberately
`cpuhp_up_callbacks`, not a claim of complete `cpuhp_online` behavior.

## Verification

- Focused debug target: 5/5 passed (`after.log.gz`).
- Complete SLUB debug and release suites: 340 passed in 31 result blocks each,
  zero failed and zero ignored (`slub-debug-final.log.gz`, `slub-release-final.log.gz`).
- Staged workspace gate: 2,058 passed in 359 result blocks, zero failed and
  zero ignored (`workspace-final.log.gz`).
- Final two-target Miri job `85d1d04e30cf` exited 0: `cpuhp_up_tests` passed
  5/5 and `flush_tests` passed 26/26, 31 total with zero failed and zero
  ignored. Live source hashes matched the staged blobs; the record and raw
  artifacts were preserved before ACK (`miri-final-job.json`, `miri-final/`,
  `miri-final-runner.log`). The integer-to-pointer warnings are existing fixture
  warnings, not test failures. Earlier BP-only Miri evidence is retained
  separately.
- `cargo fmt --check -p slub` and `cargo clippy --locked -p slub --all-targets`
  pass (`fmt-final.log`, `clippy-final.log`).
- The final corrected payload build and `xtask verify` pass with image
  `6f8cd127db935301de4f82c6682f989f390eb05d7299d4f1961da3f4c7622d74`;
  the previous image was preserved. Final QEMU matrix job `7f0dc9594984`
  exited 0 with QEMU 11.1.4: 20/20 `DIFF-PASS`, eight first-attempt model
  completions, no retries, and an unchanged image hash. Raw artifacts are
  `matrix-final/`, `matrix-final-runner.log`, and `matrix-final-job.json`;
  build receipts are `payload-final-build.log`, `payload-final-verify.log.gz`,
  `payload-final-build-record.json`, and `payload-final-hashes.txt`. The four
  regular-boot metadata checks remain `SKIPPED` because replacement `.meta`
  files were not supplied. Earlier BP-only artifacts are retained separately.

## Remaining boundaries and next action

The increasing-state walker is used by the existing offline rollback caller,
but the public BP wrapper is not wired into a complete x86 online transition.
The AP STARTING/no-fail phase, later AP online states, RCU/online-mask
publication, scheduler/IRQ/hotplug execution, and live CPUHP integration remain
open. Keep `smp`, `offline`, and `flush` in recheck. Stage this evidence and
`PROGRESS.md`, repeat staged review and `--check`, then commit the bounded unit.
A complete online implementation must preserve the split-phase ordering rather
than extending this BP walk indiscriminately.

Follow-up review: an out-of-enum prior state above `CPUHP_ONLINE` currently
takes the already-reached no-op branch. The pin's `_cpu_up` and
`cpuhp_next_state` also return without callback dispatch when
`st->state >= target`, so adding a guard would change that observable behavior.
The invalid-input policy remains open; do not change the regression without a
reference-reachable differential case.

## Dual-error correction required

A scratch C-oracle probe (`dual-error-probe.txt`) shows that when both the
original callback and its rollback fail, the pin returns the original error;
`WARN_ON` observes the rollback error but does not replace the return value.
The current Rust tests instead expect `CpuhpRollbackFailed`. The next unit must
return the original up/down error, retain `rollback_error` and partial state,
and update both dual-error regressions. The earlier passing tests do not prove
pin parity for this case.

## Live implementation status

The dual-error patch is staged in `main`. Live focused host tests pass 31/31,
and the staged workspace debug and release gates each pass 2,058/2,058 with
zero failed or ignored tests. Formatting and Clippy pass. Payload build and
`xtask verify` pass; QEMU matrix job `1f3cc254adcb` passes 20/20 (four regular
metadata checks skipped). The earlier full SLUB SMP Miri job failed with
SIGTERM and was ACKed as unverified after preserving its raw logs; fresh Miri
remains unverified.
