# Offline cleanup logging / CPU remove-reinsert — 2026-12-30

Status: partial offline-logging unit.  The current candidate image is
`b95441e170c28cbe5c0c54c3eb9533b3e58959175259bf04f602bcbabddd6b6e`, built
from staged source blob `4f63c3279351bf11453fc77ba2d7c977144dcb2d`.
`smp` remains active/`recheck`; this does not claim complete RCU, hot-add, or
SMP parity.

The earlier image `35471463304297e9cfa6bf9464ea5579d4ed75be1642613e80403c77f08f3cea`
and its build/workspace/matrix receipts are preserved as superseded history.
The current receipts use the `system-running-` prefix.

## Counterexample and fix

With `-smp 3,maxcpus=4`, the harness deletes CPU1 and re-adds it after init.
The reference and pre-fix Rust agreed on possible `0x7`, present `0x7 -> 0x5 ->
0x7`, online `0x7 -> 0x5`, and the QMP delete/re-add events.  The reference also
emitted `smpboot: CPU 1 is now offline`; the pre-fix Rust stream omitted it.
The pre-fix streams are preserved under `before/`.

Upstream emits that message from `arch_cpuhp_cleanup_dead_cpu` only when
`system_state == SYSTEM_RUNNING`
(`../ferrinux-ref/linux/arch/x86/kernel/smpboot.c:1132-1138`).  The running
transition is published after initmem finalization at
`../ferrinux-ref/linux/init/main.c:1582-1596`.

The candidate now keeps an atomic `F13_SYSTEM_RUNNING` predicate false during
boot, publishes it after `mark_readonly` and before `run_init`, and emits the
CPU-numbered message only after a successful real `remove_cpu` transition when
that predicate is set.  It does not synthesize an offline transition or alter
the mask/RCU result.  Only the running versus non-running predicate needed by
this caller is modeled; the complete system-state enum is not claimed.

An early diagnostic deletes CPU1 immediately after the SMP bring-up marker,
before init, and is **not** a valid predicate differential.  With the halt-at-init
initramfs, the reference leaves possible/present/online at `0x7` and CPU1 present;
the current Rust candidate changes present/online to `0x5` and stops at
`FERRINUX-PANIC-MODEL: acpi events gpe-signal out of model 0x0` in the latest
run.  Thus early removal admission itself remains an open hotplug/SCI mismatch.
The running predicate is source-derived and verified on the running path; the
early branch is not claimed as verified.  The earlier quick probes are retained
only as timing diagnostics.  Raw `early-masks-*.log` streams and
`early_state_masks.py` are preserved.

## Completed verification on the current image

- Build job `f68714078311` exited 0; `system-running-build-record.json` and the
  current image have the hash above.
- Workspace job `f77f390edc45` exited 0: 384 test-result rows, **2248 passed,
  0 failed, 0 ignored**.  Its header and the current index/worktree identify
  staged blob `4f63c3279351bf11453fc77ba2d7c977144dcb2d` for
  `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`.
- The running remove/reinsert differential passed on both kernels.  Both
  emitted `smpboot: CPU 1 is now offline` and `ACPI: CPU1 has been hot-added`;
  both QEMU runs exited 0.  The independent mask transitions were:

  | stage | possible | present | online |
  |---|---:|---:|---:|
  | before | `0x7` | `0x7` | `0x7` |
  | after delete | `0x7` | `0x5` | `0x5` |
  | after re-add | `0x7` | `0x7` | `0x5` |

  QMP reported the same delete (`source 3/status 132`, then `status 0`) and
  re-add (`source 1/status 0`) events.  Raw streams are preserved as
  `system-running-remove-*.log`.
- Ordinary reference and candidate boots both reached orderly shutdown with
  four CPUs and emitted no offline or hot-add message
  (`system-running-normal-*.log` and `.runner`).
- `cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin` passed
  (`system-running-verify.log`).  Target Clippy passed from `rust/` with the
  same 45-warning multiset as the prior baseline (`system-running-clippy.log`).

## Matrix result and remaining boundaries

Full Q35 matrix job `84dd35790e58` exited 0 with **20/20 DIFF-PASS**.  All eight
boots completed on attempt 1, reached the orderly-shutdown marker, and had no
model panic, offline, or hot-add message.  Every metadata file names the current
image hash.  Raw output is preserved in `system-running-matrix-final/`, with the
driver log, job receipt, and exact inputs in `system-running-matrix-*`.

Early boot-time removal admission and its ACPI model panic, production
outgoing-CPU RCU callback migration/uevent, general hotplug transitions,
scheduler/IRQ interleaving, MSI/proc/sysfs verification, full C warning
stacks/register dumps, other MPS/MADT combinations, and the remaining SMP gates
stay open.  No complete RCU or hot-add parity claim is made.

## Restored artifact after rejected ingress experiment

A rejected uncommitted ingress experiment was reverted.  Rebuilding the committed
source produced image `2a554534477fbe19744e6cb5c66ad0d6c7999a290256a392f10a019a51b762b0`
from the same source blob `4f63c327…`; its hash differs from the earlier image
because the artifact was rebuilt.  `xtask verify` and the valid running
remove/reinsert differential passed again on this image (`restore-verify.log`
and `restore-remove-*.log`).  Fresh matrix job `4de08ff55d06` exited 0 with **20/20 DIFF-PASS**.  All eight
boots completed on attempt 1 with no model panic, offline, or hot-add message;
raw output is in `restore-matrix-final/`, with `restore-matrix-driver.log`,
`restore-matrix-job.json`, and `restore-matrix-inputs.txt`.  The rejected ingress
streams and diff are preserved separately in `../early-notify-gate-20261230/`.
