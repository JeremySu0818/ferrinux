# RCU retry history fix — 2026-12-29

> **Superseded:** this three-file candidate used an artificial
> `beenonline = false` retry fixture. Use `../rcu-starting-model-20261229/`
> for the corrected `cpu_started`/`beenonline` model. These files are retained
> only as historical failed/control evidence.

Base implementation: `6e0c5791b32a6427fc58ed600a0bcc16addddbfb`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Scope and counterexample

The change adds `RcuNode::expmaskinitnext`, initializes it with the other boot
masks, and uses it for `newcpu` in `Machine::boot_cpu`. This mirrors pinned
`rcutree_report_cpu_starting` (`kernel/rcu/tree.c:4411-4455`): the starting
operation sets `qsmaskinitnext`, computes `newcpu` from `expmaskinitnext`, sets
that history mask, and increments `ncpus` only for a newly seen CPU.

The distinguishing input is CPU 1 with `qsmaskinitnext = 0`,
`expmaskinitnext = 1 << 1`, `ncpus = 2`, and `n_online_cpus = 1`, followed by
`boot_smp_cpus_if_needed(1 << 1)`. The pin requires `ncpus = 2` and
`n_online_cpus = 2`; the pre-fix Rust scratch control returned `ncpus = 3`.
Fresh-CPU controls require the first online CPU to increment `ncpus` once.
The scratch pre-fix raw log is `retry-before.log` (the assertion observed
`left: 3, right: 2`); `retry-after.log` is the fixed 3/3 control. The
regression and fresh-boot assertions are in
`rust/kernel/rcu/tests/boot_concurrency.rs` and `gp_tests.rs`.

This is a focused starting/retry fix. It does not implement the pinned
`cpu_started`, offline QS/mask transition, callback migration, or
`n_online_cpus` teardown, and it does not establish complete AP online or CPU
hotplug behavior.

## Verified commands and results

Run from `rust/` unless noted otherwise:

- `cargo test --locked -p rcu --test boot_concurrency --test gp_tests`:
  **23/23 passed** (3 boot-concurrency + 20 GP tests), 0 failed, 0 ignored.
- `cargo test --release --locked -p rcu --test boot_concurrency --test gp_tests`:
  **23/23 passed**, 0 failed, 0 ignored.
- `cargo test --locked -p rcu`: **46/46 passed**, 0 failed, 0 ignored.
- `cargo test --release --locked -p rcu`: **46/46 passed**, 0 failed, 0 ignored.
- `cargo fmt --check -p rcu`: passed with no output.
- `cargo clippy --locked -p rcu --all-targets`: passed with no warnings.
- From the repository root,
  `python3 tools/tests/context.py --exercise docs/evidence/smp-locking/rcu-retry-20261229/workspace-debug-final.log.gz`:
  **2,059 passed**, 0 failed, 0 ignored, exit 0. The gzip log binds the staged
  Rust object IDs and the pin.
- `cargo test --workspace --release --locked`: **2,059 passed**, 0 failed,
  0 ignored, exit 0. The original output is `workspace-release-final.log`.

`host-logs.tar.gz` contains all 26 raw host logs from the live attempts,
including focused, complete-RCU, lint, diagnostic, and workspace-release logs;
its contents were verified byte-for-byte after archiving.

## Failed and retry attempts

The first workspace debug attempt, `workspace-debug.log.gz`, exited 101 in the
unchanged `llist` test `del_all` (`lib/llist/tests/llist_tests.rs:84`). That
test shares a static node pool with other tests. Focused normal and serial
runs passed 9/9, and 10 additional normal focused runs all returned 0. The
failure is retained rather than hidden; its exact root cause is not claimed.
`workspace-debug-retry.log.gz` passed 2,059/2,059, and the final staged-input
run also passed 2,059/2,059. No workspace gate was narrowed or skipped.

## Input identity and remaining gates

At the final runs, current main HEAD remained the base above, the reference
HEAD matched the pin, and there were no unstaged or untracked files under
`rust`, `tools`, or `tests`. The final debug log records the staged source
snapshot. The final release run used the same unchanged inputs.

Fresh full SLUB SMP Miri, payload build/verify, and QEMU matrix verification
for this final snapshot remain to be run. The earlier fresh Miri job
`635d62f1f0a8` failed and is recorded separately under
`../slub-smp-fresh-20261229/`; it is not a pass. No full AP/RCU offline/online,
live SMP/IRQ/hotplug, or whole-rewrite completion claim is made.
