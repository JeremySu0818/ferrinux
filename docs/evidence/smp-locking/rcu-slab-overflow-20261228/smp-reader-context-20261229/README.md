# Explicit reader CPU and preflight-atomic per-CPU initialization recovery — 2026-12-29

Base implementation: `bffcdc34c503f4cad9c72d200f88b3c70d2214c3`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Status: partial `smp`/task/grace recovery; not closure of SMP, RCU, or
real scheduling.

## Contract and first divergence

Pinned `rcu_read_unlock_special` resolves `this_cpu_ptr(&rcu_data)` in the
calling context (`kernel/rcu/tree_plugin.h:751-799`). The baseline Rust
projection hard-wired slot 0. The distinguishing input has `defer_qs_pending`
set on slots 0 and 1, a task at nesting 1, and `need_qs` set. An unlock intended
for caller CPU 1 must drain slot 1 and leave slot 0 pending; the baseline drains
slot 0 instead. `before.log.gz` records that failure and the same-CPU control.

Per-CPU initialization comes from `rcu_init_one`, `rcutree_prepare_cpu`, and
`rcutree_report_cpu_starting` (`kernel/rcu/tree.c:4216-4235`, `:4316-4361`,
`:4411-4456`, `:4726-4808`). `rcu_init_one` wires `mynode` and `grpmask` for
every possible CPU; the later operations prepare and publish only the incoming
CPU. The first staged Rust initializer incorrectly initialized every possible
CPU as online. With `online=0b0101`, CPUs 0 and 2 must receive online effects,
while slots 1 and 3 retain their geometry but remain unprepared and unpublished,
with two online CPUs and node mask `0b0101`; ignoring the mask produces four
online CPUs. The regression and deliberate scratch negative controls cover that
distinction and the failure-atomicity boundary.

## Implementation

- `ThisCpu` carries an explicit CPU index. `rcu_data_on_cpu(cpu)` projects the
  static bank without installing a process-global current-CPU value;
  `rcu_data_this_cpu()` retains the BSP slot-0 behavior.
- `rcu_read_unlock_on_cpu` implements the pinned reader exit with an explicit
  caller CPU and bounds-checks that CPU before changing reader nesting. The
  existing `rcu_read_unlock` and task entry delegate to CPU 0, preserving
  current BSP behavior. No SLUB `current_cpu` migration is claimed by this unit.
- `boot_smp_cpus_if_needed(online)` validates the possible-CPU mask, checks all
  selected existing online slots before any mutation, initializes node state,
  performs possible-CPU geometry wiring, and prepares only selected slots on
  the address-stable static bank. Existing online slots are preserved; offline
  online-state is untouched and no offline transition is invented. Fresh
  full-mask banks and BSP-to-SMP upgrades retain their counts and per-slot
  callback-list initialization. The machine methods are private, so safe
  external callers cannot initialize self-referential callback lists in movable
  storage.

## Verification

`before.log.gz` records the baseline reader failure `pending0=0 pending1=1`
instead of the predicted `pending0=1 pending1=0`. `after.log.gz`,
`focused-final.log.gz`, and `focused-final-release.log.gz` record the corrected
CPU 1 observation and successful preflight regression in both profiles.
`preflight-atomicity-before.log.gz` records the old loop
initializing CPU 1 before an inconsistent CPU 2 panic (`left: 3, right: 2`);
`preflight-atomicity-after.log.gz` records the preflight fix preserving counts
and leaving CPU 1 unprepared. `final-mask-old-control.log.gz` records the
ignore-the-mask mutation failing with `left: 4, right: 2`; the source was
restored byte-for-byte before `final-focused-restored.log.gz` passes.
`invalid-cpu-before.log.gz` records the old reader entry decrementing nesting
from 1 to 0 before an out-of-range CPU panic; `invalid-cpu-after.log.gz`
records the entry check preserving nesting and the special word.
`reader-state-final.log.gz` and `reader-state-final-release.log.gz` record the
neighboring default-BSP and nesting regressions in both profiles.
`gp-tests-final.log.gz` records the 20 GP geometry and quiescent-state tests,
and `blocked-final.log.gz`/`blocked-final-release.log.gz` record the neighboring
blocked-reader control in both profiles. Panic messages in the clean focused
logs are expected negative-case hooks; the test result is `ok`.

The complete RCU/task/SLUB suites pass 382 tests in each profile for the final
inputs (`affected-debug-final.log.gz`,
`affected-release-final.log.gz`). The full live debug workspace passes 2,039
tests (`workspace-debug-final.log.gz`). Earlier candidate logs are retained
separately: `workspace-debug-mask.log.gz`, `workspace-debug-geometry.log.gz`,
`workspace-release-old.log.gz`, `workspace-release-geometry-preflight.log.gz`,
and `workspace-release-preflight-superseded.log.gz` with their job JSON files
are superseded candidates, not final-input evidence.
`workspace-release-mask-failed.log.gz` and its job JSON record job
`f5d335694813` exiting 101 with an 8,192-byte truncated log during the observed
tmpfs quota error; it has no test result. A separate scratch full-debug attempt
also stopped at a linker Bus error (`workspace-debug-scratch-link-error.log.gz`)
before any test ran. Final live release job `6dd5a2a8ef0c` passed 2,039 tests
(`workspace-release-final.log.gz`, `workspace-release-final-job.json`); the
earlier preflight release is also superseded.

The proper pinned RCU oracle runner also passed all four corpora with x8
identical repeats: `corpus` 8,724 lines, `corpus-gp` 1,386 lines, `corpus-xa`
740 lines, and `corpus-task` 1,337 lines (`oracle-final.log.gz`,
`oracle-final-provenance.json`, `oracle-final-diff-corpus*.txt`,
`oracle-final-linux-observations.jsonl`, `oracle-final-rust-observations.jsonl`,
`oracle-final-c-task-dump.txt`, and `oracle-final-rust-task-dump.txt`). A direct
invocation without
`FERRINUX_RCU_CORPUS` had skipped the oracle test; it is not counted as
differential coverage.
Formatting and Clippy pass for the final inputs (`fmt-final.log`,
`clippy-final.log.gz`). The unsuffixed, geometry-suffixed, and preflight-suffixed
affected, Clippy, fmt, and workspace logs are earlier candidate records.

The earlier union-byte fixture error (`fixture-union-error.log.gz`) and the
subsequent guard-lifetime fixture error (`guard-lifetime-error.log.gz`) are
retained; both were corrected before the clean runs. The C SLUB harness uses a
serialized BSP RCU domain, so this is a source-derived ownership regression,
not a claimed live C SMP differential. Fresh Miri was not launched: available
memory was 7,985 MiB at the final check versus the 13,312 MiB admission
requirement (earlier records were 7,566 and 8,389 MiB). Target discovery
identifies `reader_cpu_context`,
`gp_tests`, and `reader_state` as applicable.

## Remaining boundaries

This unit does not wire `SlubState::current_cpu` into grace-period polling and
does not claim real SMP scheduling, IRQ interleaving, CPU migration, or
hotplug execution. The explicit CPU entry currently has the regression caller;
no live SMP caller is claimed. Hotplug-only fields absent from `RcuData` remain
outside the model; in particular `expmaskinitnext`, `cpu_started`, and
offline/reonline transitions are not modeled, and `ncpus` uses `qsmaskinitnext`
only for this no-hotplug sequence. The next SMP unit must provide valid per-CPU
initialization and quiescent-state scheduling through real callers before
changing that path.
