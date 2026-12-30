# CPU hot-add device-check and topology integration

Status: partially addressed; the active `smp` obligation remains **recheck**.

The bounded event-1 device-check path admits DSDT firmware slots without
confusing them with native possible CPUs. Processor `proc_id`, `_MAT`-then-MADT
identity resolution, topology mapping failures, the informational LAPIC
diagnostic, and final `_OST` source 1/status 0 are implemented through the live
notification caller. Out-of-range PRES synchronization no longer grows the
native topology. The earlier bounded result and its 2,175-test workspace/matrix
evidence are in
`docs/evidence/smp-locking/hotadd-device-check-20261230/README.md`.

Local commit `c5375c9a` additionally implements uncompressed-initrd ACPI
overrides and successful hot-add registration/binding. Its workspace job
`cb170c17381e` passed 2,179 tests with zero failures or ignored cases; the
uncompressed differential emits `CPU3 has been hot-added` and `_OST` source
1/status 0. The independent state probe shows possible `0xf`, present
`0x7 -> 0xf`, and online `0x7` unchanged. Retry matrix job `2930454692bc`
passed 20/20 DIFF-PASS after the initial truncated-capture failure was
preserved and independently reproduced. See
`docs/evidence/smp-locking/hotadd-initrd-20261230/README.md` for raw logs and
input identity.

The later initrd scan is also implemented for the validated copied-table
blob: it preserves consumed override bits, skips RSDT/XSDT, and installs
unused tables through the physical-only path before `initmem_init`.  The
pre-fix counterexample and final standard/equal-revision differentials are
in `docs/evidence/smp-locking/initrd-scan-20261230/final/`; they do not close
the production RCU or lifetime gates below.

The following remain open and must not be inferred from that result:

1. Registration does not implicitly online a CPU. The fresh reference traces
   show present `0xf` with online `0x7` and no `cpu_up` call; any separate
   online request still needs the real CPUHP/AP transition and its failure
   unwind.
2. A permanent production `call_rcu` producer must be connected through a live
   XArray/SLUB caller and observed migrating during CPU offline. The earlier
   disposable XArray probe is not production evidence.
3. Valid `-smp 3,maxcpus=4` remove/reinsert now matches the reference on the
   final image `0b92ee2f…`: possible `0x7`, present `0x7 -> 0x5 -> 0x7`, and
   online `0x7 -> 0x5`, with no implicit online after re-add. The all-present
   `-smp 4` re-add control was an invalid QEMU setup, not a guest failure.
   Physical-node / registry lifetime and allocation-failure warning fidelity
   need review.
4. General AML forms, `maxcpus>4`, real scheduler/IRQ interleaving, and the
   IOAPIC misroute statistic remain separate SMP gates. Intel/Centaur
   idle-override `_PDC` capability handling remains configuration-specific work.

W+X parity now passes on the compressed final image `0b92ee2f…`: matrix job
`dbf0a7aaea47` reports zero W+X pages in all eight complete boots. The
uncompressed layout retains its pre-existing `f15 tables rsdp-bootparam` sentinel
and remains a separate open gate.

The later device-core unit on image `b200c5ad…` adds the pinned disabled/child
checks and offline/online callback, uevent, and flag ordering through the live
removal caller.  Its 2,251-test workspace and 20/20 Q35 matrix pass, and the
running remove/reinsert masks/messages match.  It does not close items 1-4:
the separate F21 mask is still cleared after `remove_cpu()` returns, netlink
uevent and physical-node/ACPI online handling remain unimplemented, and the
permanent RCU producer, early removal, and timing/interleaving gates stay open.
Evidence: `docs/evidence/smp-locking/device-offline-20261230/`.

The F21 follow-up on image `5acd5c0e…` clears the architecture online mask at
the pinned `remove_cpu_from_maps` point, before the device-core commit; the
pre-fix uevent counterexample and repaired success/failure regressions are in
`docs/evidence/smp-locking/f21-online-order-20261230/`.  Its 2,251-test
workspace and 20/20 Q35 matrix pass, and live remove/reinsert masks/messages
match.  Full online/IRQ handoff, netlink uevent, permanent RCU production,
early removal, and ACPI enable-fail remain open.

The bounded ACPI enable-fail unit on image `b1179b49…` moves subsystem init to
the pinned pre-`rest_init` position and models the observed disable flags and
messages.  Its 2,251-test workspace and 20/20 Q35 matrix pass.  The follow-up
`disabled-pci10-20261230` candidate passes 2,256 tests and Q35 matrix
`0d3ef364ff40` 20/20 on image `3ab31d87…`; the no-MCFG differential matches
through disabled PCI final quirks and stops at the level-6 device gate.  The
disabled fixed-button/legacy-serial path, NVS/calibration deferrals, early
removal, full RCU/uevent/online, and other SMP gates remain open.  Evidence:
`docs/evidence/smp-locking/acpi-enable-disable-20261230/`.

The later early-admission unit on image `58250b01…` adds deferred device
admission and completed-event gates; stopped SMP/interpreter/root and running
controls match, and its final matrix passes 20/20.  The original uncontrolled
early probe remains host-timing sensitive, so early removal and workqueue
interleaving are still open.  Evidence:
`docs/evidence/smp-locking/early-admission-20261230/`.
