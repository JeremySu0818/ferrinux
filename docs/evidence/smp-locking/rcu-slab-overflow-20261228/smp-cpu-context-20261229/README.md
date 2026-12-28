# SMP caller/GP-thread RCU context recovery — 2026-12-29

Base implementation: `0e8e27a4df5c4a7cb88f22dcc994586a9db6c973`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Status: candidate not approved for promotion; `smp` remains **recheck**.
This is not closure of RCU, task, grace, or real SMP execution.

## Contract and first divergence

Pinned `start_poll_synchronize_rcu_common` resolves `this_cpu_ptr(&rcu_data)`
in the calling context (`kernel/rcu/tree.c:3509-3529`). In contrast,
`rcu_gp_init` and `rcu_gp_cleanup` run in the GP kthread and resolve that
thread's own per-CPU slot (`tree.c:1831-2026`, `:2177-2299`, `:2304-2335`).
The per-CPU online initialization is separately performed by
`rcutree_prepare_cpu` and `rcutree_report_cpu_starting` (`tree.c:4316-4361`,
`:4411-4456`).

The baseline Rust `task::poll_grace_period` passed one hard-wired
`rcu_data_this_cpu()` slot through caller start, GP init, and GP cleanup. It
also ignored `SlubState::current_cpu`, so a caller on CPU 1 could update the
CPU 0 slot. The distinguishing input is a prestarted request with target 4,
node `gp_seq_needed=12`, and initial slot values 111 (CPU 0) and 222 (CPU 1).
Pinned caller-side start updates the caller's slot; the baseline updated slot
0 instead. The neighboring same-CPU control is included in `before.log.gz` and
`after.log.gz`.

## Implementation

- `PollRdp` keeps the same-CPU and split caller/GP forms explicit.
  `Machine::poll_normal_split` uses the caller slot only for
  `start_this_gp` and the GP slot for `gp_init`/`gp_cleanup`.
- `task::poll_grace_period_on_cpu` obtains disjoint mutable slots with
  `split_at_mut`; the existing parameterless wrapper retains the serialized
  BSP form. SLUB's real `synchronize_rcu` caller supplies its modeled current
  CPU and an explicit GP CPU rather than installing a global current-CPU
  projection.
- A fresh explicit-SMP bank is initialized on the address-stable static RCU
  array by `boot_cpus_if_needed`. The machine method is private; the safe
  wrapper cannot initialize self-referential callback lists in movable
  storage. The GP CPU 0 choice is the existing serialized model, not a claim
  about real GP-thread scheduling.

## Verification

`before.log.gz` records the failing baseline observation
`control=(12, 222) caller1=(12, 222)` instead of the predicted `(111, 12)`.
`after.log.gz` records the corrected control and split observations plus the
fresh-bank initialization observation: GP CPU 0 has sequence 1 and mask 1,
caller CPU 1 remains sequence 0 and mask 2, and the node mask is `0b1110`.
The complete affected RCU/task/SLUB suites pass in debug and release
(`affected-debug.log.gz`, `affected-release.log.gz`). The staged debug
workspace passes 2,037 tests (`workspace-debug.log.gz`). Job `c6e5708e2937`
is only a candidate result and will not be used to promote the patch.
Formatting and Clippy pass for the touched crates (`fmt-clippy.log.gz`).

The C SLUB harness uses a serialized BSP RCU domain, so this is a source-
derived ownership regression, not a claimed live C SMP differential. Fresh
Miri was not launched: available memory was 8,389 MiB versus the 13,312 MiB
admission requirement. `run_miri.py -p slub --slub-smp --list-targets` now
includes `smp_context_tests`.

## Initialization blocker

A scratch follow-up added fail-loud checks for `beenonline`, `grpmask`, and
`mynode_is_root`. The new context regression passes after initializing its
slots, but the complete affected suite fails
`slub::flush_tests::shrink_flush_overflow_retains_and_retries`: that fixture
sets `state.current_cpu = 1` without initializing RCU CPU 1. The unvalidated
candidate silently uses the zeroed slot, so its green suite does not establish
a valid initialized-CPU contract. The candidate is therefore not approved for
commit. Automatic per-CPU initialization is not a safe shortcut either: it
changes GP online masks and requires a quiescent-state scheduling design and
differential verification. See `/tmp/opencode/smp-validation-blocker.md` for
the scratch experiment and `/tmp/opencode/smp-next-design.md` for the next
required evidence. The reverse patch was also checked in a scratch export:
all three modified production files match HEAD byte-for-byte and the new test
file is absent after reversal.

## Remaining boundaries

`rcu_data_this_cpu()` in the reader's `rcu_read_unlock_special` path still
has a separate hard-wired projection; this unit does not close the task/grace
reader obligation. Real scheduling, IRQ interleaving, CPU migration,
hotplug-only fields, and live SMP execution remain unverified. Actual
per-CPU hotplug initialization and rollback are not claimed from the static
bank initialization helper.
