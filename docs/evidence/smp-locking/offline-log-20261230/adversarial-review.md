# Adversarial review — offline cleanup logging

## Scope and strongest claim

The patch adds the offline message after a successful CPU removal and models the
pinned `SYSTEM_RUNNING` predicate with `F13_SYSTEM_RUNNING`.  The claim is limited
to the running remove/reinsert path on image `b95441e1…`; it is not a claim of
complete hotplug, RCU, system-state, or SMP parity.

Upstream `arch_cpuhp_cleanup_dead_cpu` (`smpboot.c:1132-1138`) emits only for
`SYSTEM_RUNNING`, after `cpuhp_bp_sync_dead` has observed the AP dead report
(`kernel/cpu.c:360-374`).  The payload publishes its predicate after
`mark_readonly` and before `run_init`, matching the init/main.c:1582-1596
transition.  The atomic uses the same sequential ordering as the surrounding
online-mask updates.  Only the running/non-running distinction needed by this
caller is represented; the other enum states remain unmodeled.

## Valid differential and neighboring control

The post-init CPU1 delete/re-add probe independently observes possible, present,
and online masks, QMP events, and serial messages on both kernels.  Both emit the
offline and hot-add messages, and the mask sequence is `0x7 -> 0x5 -> 0x7` for
present and `0x7 -> 0x5` for online after re-add.  Ordinary boots provide the
neighboring control: no offline or hot-add message and orderly shutdown.  The
workspace, image verifier, target lint, package formatting, and full Q35 matrix
all pass on the same image.

## Surviving alternative: early notification admission

A log-only implementation could pass the running probe while still admitting an
early CPU removal incorrectly.  The first quick early probe was therefore not
accepted as proof.  The stronger halt-at-init probe reads live masks and shows
the actual distinction: the reference retains possible/present/online `0x7` and
CPU1, whereas Rust changes present/online to `0x5`, emits delete events, and
reaches an ACPI model panic.  See `early-masks-compare.txt` and the raw
`early-masks-*.log` files.

This does not invalidate the source-derived running predicate or the valid
running differential.  It does invalidate any broader claim that early removal
is correct or that the new predicate has been differentially verified on that
branch.  The next decisive work is to trace ACPI notification/SCI admission and
deferral before `SYSTEM_RUNNING`, then reproduce the reference's retained-CPU1
state without a model panic.  Until that producer and caller are implemented,
the early-hotplug gate remains open.

## Evidence boundary

Build/workspace/matrix success covers the ordinary boot matrix, not the early
notification case.  No synthetic RCU completion, warning stack, register dump,
or topology result is inferred from these logs.  Production outgoing-CPU RCU
migration/uevent and the other SMP obligations remain open.
