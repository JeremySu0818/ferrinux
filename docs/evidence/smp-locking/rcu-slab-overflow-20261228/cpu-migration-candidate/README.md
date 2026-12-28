# Rejected RCU current-CPU projection candidate

## Distinguishing case and result

A scratch regression assigned distinct `qlen_last_fqs_check` values to RCU
slots 0 and 1, called `SlubState::migrate_to(1)`, and then restored CPU 0.
The baseline always projected slot 0, so the CPU 1 observation incorrectly
returned 11 instead of 22 (`before.log.gz`).

A candidate added a global current-CPU atomic, used it in `ThisCpu` dereferences,
and called its setter from `SlubState::migrate_to`. After correcting the external
crate namespace, the focused regression passed (`focused-after.log.gz`). RCU's
own tests and formatting/Clippy also passed (`rcu-tests.log.gz`,
`fmt-clippy.log.gz`).

## Why it was rejected

The complete SLUB debug and release suites both failed
`shrink_flush_overflow_retains_and_retries` with `RcuGracePending`
(`slub-debug-failure.log.gz`, `slub-release-failure.log.gz`). Direct SLUB CPU
assignments can diverge from the new global projection and leave grace-period
polling on an uninitialized slot. The candidate therefore does not establish a
safe migration contract and was not promoted.

The scratch export was restored to committed `28311e16` sources. The candidate
patch is retained outside the repository at `/tmp/opencode/smp-cpu-candidate.patch`.
The CPU mapping remains an open foundation obligation; no production RCU or
SLUB migration behavior was changed.

## Actor and initialization analysis

The failed global projection also conflated two pinned execution contexts.
`start_poll_synchronize_rcu_common` uses the caller's `this_cpu_ptr` for the
poll request (`kernel/rcu/tree.c:3509-3529`), whereas `rcu_gp_init` and
`rcu_gp_cleanup` run in the GP thread (`tree.c:2304-2335`).  The C SLUB
harness explicitly keeps that GP thread and the other SLUB CPUs on a
serialized BSP RCU domain (`tools/oracle/rcu/slub.c:7-15`).  A future SMP
repair therefore needs separate caller and GP-thread CPU contexts plus the
per-CPU online initialization from `rcu_init_one` and
`rcutree_report_cpu_starting`; a single global current-CPU atomic cannot
represent those ownership rules.  No production RCU or SLUB migration
behavior was changed by this analysis.
