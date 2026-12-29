# Reader unlock versus AP startup — 2026-12-29

Base implementation: `1de7df4059e72cc0e870e75eebe705f024da3e49`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Status: partial `smp` recovery; this is a host-model interleaving, not SMP,
RCU, scheduler, IRQ, or hotplug closure.

## Contract and first divergence

The pinned `__rcu_read_unlock` decrements the reader nesting and calls
`rcu_read_unlock_special` for an outermost reader with a nonzero special word
(`kernel/rcu/tree_plugin.h:431-449`). The special path reaches
`rcu_preempt_deferred_qs_irqrestore` (`tree_plugin.h:477-589`); its blocked-reader
leg takes `raw_spin_lock_rcu_node` at `:533`. AP initialization takes the same
node lock in `rcutree_prepare_cpu` (`kernel/rcu/tree.c:4316-4361`, `:4324` and
`:4344`) and publishes the incoming CPU in `rcutree_report_cpu_starting`
(`tree.c:4411-4455`, especially `:4429-4454`).

The old Rust reader special entry instead evaluated the panicking
`gp_state()` and `rcu_data_on_cpu()` borrows (`rust/kernel/rcu/src/reader.rs`,
`rust/kernel/rcu/src/slot.rs:52-54`). AP startup already used the waiting boot
borrow helper. A reader can therefore decrement nesting and then panic before
its special cleanup, leaving the special word and deferred per-CPU state
unfinished.

## Distinguishing inputs and predictions

1. A CPU 0 reader has nesting 1 and special word `0x0100` (`need_qs`), with
   deferred-QS pending on CPU 0 and on valid online control CPU 2. CPUs 0 and 2
   start online (`0b0101`); CPU 1 starts concurrently. Holding the GP slot
   forces the old reader to encounter the overlapping borrow. The predicted
   old result is nesting 0 followed by `overlapping kernel state borrow`, with
   cleanup unfinished. The repaired result is special word 0, CPU 0 idle, AP
   publication of mask `0b0111`, CPU 1 idle, CPU 2 still pending, and a later
   caller-CPU-1/GP-CPU-0 poll completing.
2. A real grace-period poll queues a CPU 0 reader on `blkd_tasks`. The per-CPU
   bank is then held while CPU 1 starts and the reader unlocks. The old result
   is the same overlapping-borrow panic. The repaired result removes the
   blocked list entry, clears `rcu_blocked_node`, preserves the original GP
   target, and completes that target with distinct caller/GP CPUs.

The final regressions were also run against a disposable archive of `HEAD`
with only the new test file added. Both failed there with the predicted panic
and exit 101; see `before-final.log` and the command in `commands.txt`.

## Implementation

`rust/kernel/rcu/src/gp.rs` now shares a try-acquisition helper between polling
and reader cleanup. It acquires GP then per-CPU storage, dropping the GP guard
if the per-CPU bank is busy. `borrow_read_unlock_state` retries that acquisition
instead of panicking, avoiding a lock-order cycle with AP startup. The reader
entry keeps the pinned nesting decrement and special-word ordering; only the
special cleanup's slot acquisition changes. The acquisition is non-reentrant,
as the pinned raw RCU-node lock is. No GP transition, callback, or online mask
is invented by the reader path.

## Verification

- Final debug focused target: `cargo test --locked -p task --test startup_race`
  passes 2/2; raw log `after-final-debug.log.gz`.
- Affected RCU/task/SLUB release suites pass 393 tests in 44 result blocks,
  with zero failed and zero ignored (`affected-release-final.log.gz`).
- Staged debug workspace gate exits 0 with 2,053 passed in 358 result blocks,
  zero failed and zero ignored (`workspace.log.gz`). The full release workspace
  independently passes the same 2,053/358 counts (`workspace-release-final.log.gz`).
- Focused Miri job `a6566cc8199e` exited 0 and passed both expected tests with
  zero failed and zero ignored. Its live files matched the staged blob IDs;
  the record and raw logs were preserved before ACK (`miri-job.json`, `miri/`,
  `miri-runner.log`).
- The pinned four-corpus RCU differential passes with eight identical repeats:
  corpus 8,724 lines, corpus-gp 1,386, corpus-xa 740, and corpus-task 1,337.
  All diff files are empty and the Linux/Rust observation JSONL files are
  byte-identical (`oracle-final.log`, `oracle-diff-*.txt`, and observation files).
- `cargo fmt --check` and `cargo clippy --locked --all-targets` pass for both
  touched crates (`fmt-*-final.log`, `clippy-*-final.log`).
- The payload build and `xtask verify` pass. The image SHA-256 is
  `2f424ffcaeb915a080d7a090ad08e8e0bfc17cce2a7c99d3b12cac5e69d8c3e9`;
  the previous image was preserved before the build. QEMU matrix job
  `4bb0a3392e95` exited 0 with QEMU 11.1.4: 20/20 `DIFF-PASS`, eight boots
  reached the model on attempt 1 with no retries, and the image hash stayed
  unchanged. Raw receipts and logs are under `matrix/`; `matrix-runner.log` and
  `matrix-job.json` preserve the job result. The four regular-boot condition-
  equivalence checks remain `SKIPPED` because replacement `.meta` files were
  not supplied; this is not a live SMP/IRQ verification.

## Remaining boundaries and next action

The test does not race a GP poll against the reader's task-pool borrow, does not
exercise live scheduler migration/IRQ interleaving/hotplug, and does not close
full RCU initialization or the full SLUB SMP Miri gate. No live payload
reader-unlock caller was found; the payload matrix covers the existing boot
callers only. Keep `smp`, `task`, and `grace` in recheck. The matrix is inspected
and ACKed; stage the evidence and handoff, repeat `--skills`, review, and
`--check`, then commit the verified unit. Retest non-pair readers, live hotplug,
and the worker prerequisites next.
