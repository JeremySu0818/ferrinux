# F21 online-mask ordering — 2026-12-30

Status: partial follow-up to the device-core offline unit.  `smp` remains
active/`recheck`; this does not claim the complete online transition, IRQ
handoff, netlink uevent, or SMP parity.

## Contract and counterexample

Pinned x86 `remove_cpu_from_maps()` clears `cpu_online` inside
`cpu_disable_common()` before the control-CPU teardown and before
`device_offline()` emits `KOBJ_OFFLINE` and sets the device flag
(`arch/x86/kernel/smpboot.c:1349-1372`, `drivers/base/core.c:4269-4295`).
The previous Rust payload cleared `F21_ONLINE` only after `remove_cpu()`
returned, after the device-core commit.

The host counterexample records the mask inside the offline uevent filter.
Before the repair it observed `0b11`; the pinned ordering requires `0b01`
(CPU0 remains online, CPU1 is cleared).  The raw failing run is `before.log`.

## Repair and host verification

`cpuhp_offline_with_owner_and_mask()` clears the supplied architecture mask at
the same point as `state.cpu_online[cpu] = false`, before RCU reporting and
before the device-core commit.  The existing no-mask owner entry point is
unchanged.  The payload passes `F21_ONLINE` and no longer clears it after the
walk.  A later teardown error leaves the architecture mask cleared without
committing the device offline flag or emitting the offline uevent.

The focused `drivers-base --test cpu_hotplug` suite passes 10 tests, including
this ordering assertion and the failure-path mask assertion.  The final staged
workspace exercise `RUN.log.gz` passes **2,251 tests, 0 failed, 0 ignored**.

## Payload verification

- Build job `4db9bf157398` exited 0 on image
  `5acd5c0e833dbfaa1a91ee1fcc7ee90f2266822087bb67f62eb5104e9f7e74b3`;
  `xtask verify` passed.  Bare-target Clippy passed with the same 45-warning
  multiset as the preceding baseline.
- Q35 matrix job `0125d765043e` passed **20/20 DIFF-PASS**, with eight complete
  boots on attempt 1.  `matrix-validation.log` independently checks every log,
  comparison, metadata record, and the image hash; raw output is in
  `matrix-logs.tar.gz`.
- The live remove/reinsert comparison on both kernels matched possible `0x7`,
  present `0x7 -> 0x5 -> 0x7`, online `0x7 -> 0x5`, the QMP OST statuses, and
  both serial messages.  Fixed-delay host QMP response/event interleaving is
  not claimed as a parity result.  Raw logs are `remove-*-qmp.log` and
  `remove-*-serial.log`.

## Remaining boundaries

The AP startup/online path, IRQ handoff, permanent production RCU callback
production/migration, netlink uevent and MODALIAS contents, physical-node ACPI
online handling, early boot-time removal, ACPI enable-fail/disable continuation,
type-2 raw-NULL behavior, and the other MPS/MPC/physical-map/warning/MSI/proc
and SMP gates remain open.
