# CPU hot-add device-check and topology integration

Status: partially addressed; the active `smp` obligation remains **recheck**.

The bounded event-1 device-check path now admits DSDT firmware slots without
confusing them with native possible CPUs. Processor `proc_id`, `_MAT`-then-MADT
identity resolution, topology mapping failures, the informational LAPIC
diagnostic, and final `_OST` source 1/status 0 are implemented through the live
notification caller. Out-of-range PRES synchronization no longer grows the
native topology. See
`docs/evidence/smp-locking/hotadd-device-check-20261230/README.md` for the
2,175-test workspace result, release tests, differential probes, and 20/20
matrix.

The following remain open and must not be inferred from that result:

1. A successful `topology_hotplug_apic` lookup still needs the real
   `acpi_processor_hotadd_init` registration, `_PDC`/driver binding, failure
   unwind, and online transition. The Rust caller returns the explicit
   `HotaddUnsupported` boundary instead of committing a partial CPU.
2. A permanent production `call_rcu` producer must be connected through a live
   XArray/SLUB caller and observed migrating during CPU offline. The earlier
   disposable XArray probe is not production evidence.
3. Online-capable possible-but-not-present topology and remove/reinsert remain
   unverified. Both disposable remove/reinsert controls abort inside QEMU
   before a `device_add` response.
4. General AML forms, `maxcpus>4`, real scheduler/IRQ interleaving, the IOAPIC
   misroute statistic, and W+X parity remain separate SMP gates.
