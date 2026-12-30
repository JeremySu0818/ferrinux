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

The current candidate additionally implements uncompressed-initrd ACPI
overrides and successful hot-add registration/binding. Its workspace job
`a0f8ca82b8c6` passed 2,179 tests with zero failures or ignored cases; the
uncompressed differential emits `CPU3 has been hot-added` and `_OST` source
1/status 0. The independent state probe shows possible `0xf`, present
`0x7 -> 0xf`, and online `0x7` unchanged. See
`docs/evidence/smp-locking/hotadd-initrd-20261230/README.md` for raw logs and
input identity.

The following remain open and must not be inferred from that result:

1. Registration does not implicitly online a CPU. The fresh reference traces
   show present `0xf` with online `0x7` and no `cpu_up` call; any separate
   online request still needs the real CPUHP/AP transition and its failure
   unwind.
2. A permanent production `call_rcu` producer must be connected through a live
   XArray/SLUB caller and observed migrating during CPU offline. The earlier
   disposable XArray probe is not production evidence.
3. Remove/reinsert remains unverified. Both disposable controls abort inside
   QEMU before a `device_add` response. Unused initrd override tables also need
   the later `acpi_table_initrd_scan` installation path, and physical-node /
   registry lifetime and allocation-failure warning fidelity need review.
4. General AML forms, `maxcpus>4`, real scheduler/IRQ interleaving, the IOAPIC
   misroute statistic, and W+X parity remain separate SMP gates. Intel/Centaur
   idle-override `_PDC` capability handling remains configuration-specific work.
