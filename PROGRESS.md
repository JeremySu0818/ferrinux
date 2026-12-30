# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Earlier verified units and raw evidence remain under
`docs/evidence/smp-locking/`; the missing-MADT control remains partial.

Earlier committed SMP/RCU/ACPI units and their matrices remain recorded in
`docs/evidence/smp-locking/`; type-2, full RCU/IRQ/online and other SMP gates
remain open. Partial platform/PCI uevent images `ed25dcae…` and `d56f5c5d…`
retain their historical 20/20 matrices and running-differential evidence.

Current CPU candidate: `x86-cpuid` implements raw/scattered/speculation
collection, dependencies, forced masks, AMD family-0x0f canonicalization and
SMP reduction; other vendor/family paths return `Unsupported`. Image
`81eb4fac…` passes `xtask verify`; `RUN-final.log` passes 2,286 tests and
final Q35 matrix `7a43df6fd1d3` passes 20/20. Six final-image production
callback dumps match reference MODALIAS bytes, and all BINDs carry
`DRIVER=processor` (see `docs/evidence/smp-locking/cpu-capability-20261230/uevent/final3/`).
This is gdb observation, not userspace sysfs/netlink parity. Other
vendor/family, heterogeneous AP, auxiliary/multi-ID ACPI/OF, socket/sysfs,
full RCU/IRQ/online and type-2 gates remain open.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/smpboot.c:1349-1372 rust/mm/slub/src/cpuhp.rs:562-665 rust/drivers/base/tests/cpu_hotplug.rs:177-296
```

Jobs: docs/engineering/job-delivery.md.
