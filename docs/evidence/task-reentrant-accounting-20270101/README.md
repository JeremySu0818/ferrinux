# IRQ-reentrant CPU accounting — 2027-01-01

## Defect and fix

A host probe that held `current_task_mut()` and requested a periodic tick
returned `Err(Busy)`. The payload's tick path converted that borrow failure into
`FERRINUX-PANIC-MODEL: irq substrate cpu-accounting-tick out of model 0x0`.
The failed firmware-only Q35 attempt is preserved in
`../firmware-map-early-20270101/matrix-failed/`.

CPU accounting now lives in separate stable per-task `CpuAccounting` objects,
with atomic fields and CAS timestamp updates. Nanosleep generation, clock,
active, and fired state share one atomic word so a stale tick cannot write a
fired bit after a serialized rearm/disarm. Global tick, mode, sleep, nanosleep,
and readback paths resolve those objects without borrowing the task slot or
waiting for an interrupted writer. Arm/disarm remain process-context transitions
with IRQ exclusion in the live caller. Standalone `Task` values retain embedded
accounting state for independent host tests. Production task IDs use
`G_TASK_ACCOUNTING`.

The HPET RTC endstate gate now reads `F14A_HPET_FIRED` and T1 CFG in one
IRQ-excluded snapshot and restores the prior interrupt state before asserting.
This removes the race where IRQ8 could change the channel between the two reads
and produce a false lifecycle mismatch.

## Verified evidence

- The new `tick_during_current_task_guard_does_not_reborrow_the_slot` regression
  passes: a tick and readback complete while the current-task guard is held.
  The original probe changed from `Err(Busy)` to `Ok(false)`.
- `workspace-accounting.log.gz` in the firmware evidence directory: **2713
  passed, 0 failed**, exit 0, with all intended Rust inputs in its header.
- `workspace-lockfree.log.gz`: **2713 passed, 0 failed**, exit 0, with all 11
  staged Rust inputs matching the index.
- `workspace-nanosleep.log.gz`: **2715 passed, 0 failed**, exit 0, with all 12
  staged Rust inputs matching the index. This includes the two stale-claim
  nanosleep regressions for disarm and rearm.
- `workspace-acceptance.log.gz`: **2716 passed, 0 failed**, exit 0, with all 13
  staged Rust inputs matching the index. This adds the zero-task boot-boundary
  regression to the accounting protocol coverage.
- `workspace-release-acceptance.log`: **2716 passed, 0 failed across 436 result
  rows**, exit 0, with all 13 staged Rust inputs matching the index.
- `workspace-hpet-retry.log.gz`: **2716 passed, 0 failed**, exit 0, with all 13
  staged Rust inputs matching the index. The earlier `workspace-hpet.log.gz`
  SLUB failure is retained with its focused passing rerun.
- `workspace-release-hpet.log`: **2716 passed, 0 failed across 436 result
  rows**, exit 0, with the same 13 inputs matching.
- `workspace-release-nanosleep.log`: earlier **2715 passed, 0 failed across 435
  result rows**, exit 0; retained as historical evidence.
- `workspace-release-final.log`: earlier **2713 passed, 0 failed across 434
  result rows**, exit 0; retained as historical evidence.
- `payload-build-record-hpet.json`: image
  `4e34b2d9e60da709fddad2b4463bd6de462bb99c75417db31c76ad1e1f6d2ff5`
  passes `xtask verify`; four focused 512 MiB flag boots pass without an HPET
  panic. Its final Q35 matrix passed 20/20 with full raw boots; see
  `matrix-hpet-passed/`. The earlier acceptance image and its failed matrix are
  retained in `matrix-acceptance-failed/`.
- `payload-build-record-lockfree.json`: earlier image
  `7fd6c9be1c5240b9b3eb78ad4712b32599b4dfedd6e401b4ea515f339b749736`;
  its failed matrices are retained and are not passing evidence.
- `cargo test --locked -p task` (library protocol tests and the separate
  zero-task boot-boundary target), `cargo test --release --locked -p task`,
  `cargo clippy --locked -p task --all-targets`, and
  `cargo fmt --check -p task` pass.

## Remaining gates

The failed seqlock matrix is not a passing result. Job `be65d4bb0a97` exited
0 with 20/20 reports, but its raw `reg-2048` log omitted the normal boot
sequence after `..TIMER`; it is preserved in
`matrix-lockfree-anomalous-reg2048/` and is not payload acceptance evidence.
The fresh job `7d2b139a4e7f` failed 19/20: `reg4096` timed out before kernel
output, and `reg2048` was truncated again; see
`matrix-lockfree-verify-failed/`. Debug and final release workspaces pass; the
HPET-snapshot Q35 matrix passed 20/20. The matched NPROC probe remains
DIFF-FAIL (reference 7881, candidate 8028); see `nproc-hpet/`. The failed
acceptance matrix is preserved in `matrix-acceptance-failed/`. Real SMP/RCU
interleaving, scheduler
context switches/migration, full per-CPU geometry, E820 resource-array/tree
work, and NPROC parity remain open.
