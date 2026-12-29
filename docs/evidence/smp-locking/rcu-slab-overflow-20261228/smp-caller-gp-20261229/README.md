# SMP caller/GP and task CPU context recovery — 2026-12-29

Base implementation: `d7ea0733308f3647d6b80238bd6177a63ba92f60`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Status: partial `smp`/task/grace recovery; this is not closure of SMP,
RCU, the allocator, MM, or VMA work.

## Counterexamples and ownership

Pinned `start_poll_synchronize_rcu_common` resolves `this_cpu_ptr(&rcu_data)`
in the calling context (`kernel/rcu/tree.c:3509-3529`), whereas the GP
thread calls `rcu_gp_init` and `rcu_gp_cleanup` in its own context
(`kernel/rcu/tree.c:2304-2336`). The baseline Rust poll used one slot for
both. With caller CPU 1, GP CPU 0, and distinct `gp_seq_needed` values in
slots 0 and 1, the baseline produced `(12, 222)` instead of the required
`(111, 12)`. `caller-slot-before.log` records that failure; the final
focused and affected runs record the corrected caller/GP projection.

A second counterexample exposed a false completion in the first explicit
SMP schedule. A reader on CPU 2, caller CPU 1 already quiescent, GP CPU 0,
and a wait snapshot from before the current GP allowed the caller-side
context switch to hide the reader from `gp_tasks`; the schedule then supplied
CPU 2's QS and returned success with `nesting=1` and `blocked=1`.
`remote-reader-before.log` records `completed=true`, `wait=None`, and the
still-active reader. The final implementation context-switches each reader
on its own modeled CPU and keeps that wait pending; the same regression
then unlocks on CPU 2 and verifies eventual completion.

The preflight regression uses two active readers, the second on an offline
CPU. It requires a panic before the first reader is queued or any GP state
changes. `preflight-negative-control.log` records the missing-validation
control; `preflight-restored.log` records the clean restored implementation.
A neighboring regression rejects changing an active task's CPU without the
scheduler context-switch operation.

## Implementation

- `PollRdp` and `Machine::poll_normal_split` keep disjoint caller and GP
  `RcuData` slots. `start_this_gp` uses the caller slot; GP init and cleanup
  use the GP-thread slot. The existing same-context poll remains available.
- `Machine::quiesce_cpu` performs the pinned `rcu_qs` plus
  `rcu_check_quiescent_state` pair. The explicit SMP wrapper schedules two
  such events per non-GP online CPU, matching the pin's first-Q/re-arm and
  second-Q/report discipline, followed by one bounded GP retry. The legacy
  `poll_grace_period` wrapper does not implicitly schedule remote QS.
- `G_TASK_CPU` is explicit scheduler metadata outside the pinned task field
  subset, defaulting to BSP for all existing corpora. `set_current_on_cpu`,
  `set_task_cpu`, and `current_cpu` provide checked projections. Polling and
  unlocking use the same per-task CPU. Active-reader CPU changes are rejected
  before mutation; real migration still requires the scheduler operation.
- Every active reader's CPU is validated before the first context-switch
  mutation. Offline or uninitialized reader CPUs fail loudly rather than
  being silently hidden by the QS schedule.
- SLUB `dispatch_batch` passes `state.current_cpu` as the caller and CPU 0 as
  the modeled GP thread. The overflow fixture explicitly initializes online
  mask `0b0011`; polling does not initialize missing slots or change the
  online mask implicitly.

## Verification

The final focused task regression passes 3 tests in `final-focused.log`.
The complete RCU/task/SLUB suites pass 386 tests in 41 result blocks in each
profile (`final-affected-debug.log` and `final-affected-release.log`), with
zero failures, ignored tests, filtered tests, or count mismatches. Formatting
and Clippy pass for the touched crates (`final-fmt.log`, `final-clippy.log`).

The definitive staged debug workspace passes 2,043 tests in 355 result blocks
with the same clean counts (`workspace-debug-final.log.gz`). Its header binds
the base, pin, and all six staged Rust object IDs. Final release job
`db7d7b02f45b` also passed 2,043 tests in 355 clean result blocks
(`workspace-release-final.log`, `workspace-release-final-job.json`; raw log
SHA-256 `a01cfe51ed365416838f8e35fa2b1a22d983d0c7ec25ab6cdc40ff5aadb7f85f`).
The release log has the same four pre-existing warning lines as the prior
reader baseline and no new warning or failure diagnostics.

The proper pinned RCU oracle runner passes all four corpora with x8 identical
repeats: `corpus` 8,724 lines, `corpus-gp` 1,386, `corpus-xa` 740, and
`corpus-task` 1,337 (`oracle.log.gz`, `oracle-diff-corpus*.txt`, and the
associated provenance/observation files). The four diff files are empty and
the final task C/Rust dumps compare byte-for-byte. These oracle corpora cover
the existing machine/reader operations; the new explicit SMP schedule is a
source-derived serialized-model regression, not a live C SMP differential.

The earlier caller-only candidate logs (`workspace-debug.log.gz`,
`workspace-release.log`, `workspace-release-job.json`, the `*-task-cpu`
workspace logs/receipts, and the earlier `affected-*`, `fmt.log`, `clippy.log`,
and `task-cpu-focused.log` records) are retained as superseded candidates.
They predate the remote-reader false-completion fix or the final active-
migration guard and are not final-input evidence. The negative and restored
preflight logs are retained separately.

Miri was not launched: the recorded admission requirement remains 13,312 MiB,
while the last recorded available memory was 7,985 MiB. Discovery includes
`slub::smp_context_tests` and `task::smp_reader_context`; no Miri pass is
claimed.

## Remaining boundaries

Real SMP scheduling, IRQ interleaving, CPU migration, and CPU hotplug remain
unverified. Production boot/CPUHP initialization of the RCU per-CPU bank is
still not wired through a live producer; the new tests use explicit fixture
initialization. The task CPU map does not implement migration ordering or
hotplug transitions. No live SMP, allocator, RCU, MM, VMA, or registry closure
is claimed. The next decisive work is real producer initialization and
scheduler/IRQ/hotplug verification, followed by the registered ctor and
registry obligations.
