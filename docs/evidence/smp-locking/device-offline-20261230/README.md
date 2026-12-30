# Device-core CPU offline/online transition — 2026-12-30

Status: partial, verified unit.  The active `smp` obligation remains
**recheck**.  This is not a claim of complete CPU hotplug, RCU, uevent, or SMP
parity.

## Contract and counterexample

Pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` reaches CPU removal
through `remove_cpu()` -> `device_offline()` -> `cpu_subsys_offline()` ->
`cpu_device_down()` (`drivers/base/cpu.c`, `kernel/cpu.c`, and
`drivers/base/core.c`).  `device_offline()` checks `offline_disabled` and
online children, invokes the bus callback, emits `KOBJ_OFFLINE`, and only then
sets the device offline flag.  `device_online()` performs the reverse callback,
`KOBJ_ONLINE`, and flag sequence.

The previous Rust caller ran the CPUHP/RCU walk directly and set the device flag
afterward.  It skipped the device-core disabled/child checks and offline/online
publication.  The candidate adds those operations through the live ACPI
notification caller while retaining the existing production `RcuOfflineOwner`.
Bus callback presence is explicit; callback bodies remain with their architecture
owner rather than being hidden in a global.

Device-core errnos are carried as `SlabError::DeviceHotplug`, so an online child
returns `-EBUSY` without being mislabeled as an RCU barrier failure.  Callback
errors precede the uevent and flag commit.

## Verified candidate

- Focused `drivers-base --test cpu_hotplug`: **10 passed**, including real CPU
  registration, offline/online publication, idempotent already-offline behavior,
  callback-failure ordering, and an online-child `-EBUSY` control.
- Final staged workspace exercise `RUN.log.gz`: **2,251 passed, 0 failed, 0
  ignored**, exit 0.  `RUN-pre-error-carrier.log.gz` and
  `RUN-error-carrier-expectation.log.gz` preserve superseded attempts.
- Build job `911f4c37f2d4`: exit 0.  Image
  `b200c5ad78f11bb33b1ea139ca1c4b15ee3ac2f1760f1593af3ce8402553245d`;
  `xtask verify` passed (`verify.log`).  The earlier launch-error job
  `39cfa0a70516` is preserved separately and ran no build.
- Bare-target kernel Clippy passed.  Its 45-warning multiset is identical to the
  pre-change baseline; `drivers-base`, `slub`, `pci`, and `input` Clippy also
  passed.  Package-wide fmt still reports pre-existing formatting debt in
  untouched files; changed files are rustfmt-clean and the bare-target fmt check
  passes.
- Q35 matrix job `a9d7c5525954`: **20/20 DIFF-PASS**, eight complete boots, all
  on attempt 1.  `matrix-validation.log` independently checks all logs,
  comparisons, metadata, and the image hash; raw output is in
  `matrix-logs.tar.gz`.
- Running remove/reinsert probes on both kernels matched possible `0x7`,
  present `0x7 -> 0x5 -> 0x7`, online `0x7 -> 0x5`, the QMP OST statuses, and
  both serial messages (`smpboot: CPU 1 is now offline` and
  `ACPI: CPU1 has been hot-added`).  Fixed-delay host QMP response/event
  interleaving is not claimed as a parity result.

## Inconclusive synchronization probe and remaining gates

`sync_probe.py` waited for the final `DEVICE_DELETED` event before issuing
`device_add`.  Both reference and Rust timed out identically after the LAPIC
deletion event; the raw logs are preserved as `sync-*-qmp.log`.  This harness
therefore does not establish a Rust-only ordering defect or parity.  The
fixed-delay probes remain the valid mask/message comparison, not a strict QMP
ordering comparison.

The following remain open and must not be inferred from the green matrix:

1. The payload still clears its separate `F21_ONLINE` mask after
   `remove_cpu()` returns.  The pinned architecture mask is cleared inside the
   outgoing-CPU disable path before the device-core offline commit; exact
   cross-observer ordering and the full online transition remain open.
2. The kobject walk now includes offline/online actions, but netlink uevent
   broadcast, MODALIAS contents, physical-node ACPI offline/online handling,
   and sysfs/proc consumers are not claimed.
3. Permanent production RCU callback production/migration, real scheduler/IRQ
   interleaving, early boot-time CPU removal/SCI deferral, ACPI enable-fail /
   disable continuation, type-2 raw-NULL behavior, and the other MPS/MPC,
   physical-map, warning, MSI/proc, and SMP gates remain open.

Evidence and exact input receipts are in this directory; `PROGRESS.md` and
`docs/inventory/dependency-tracking.md` retain the active blockers.
