# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Range 6b737a8e..3dceac08 inventoried, full kernel audit complete, repairs in
progress. See docs/evidence/smp-locking/review-85-20261230/README.md for
details and limits. Netlink/init (2,298), IDA/HID (2,302), 244 archived loose
records, PCI/PIIX (2,319 + PC trace) and SLUB delivery (2,322) committed.
SLUB/RCU/CPUHP/XArray/cpudev repairs (safe IRQ guard, unwind guard, target-CPU
RCU routing, GP stamp translation, retry idempotency, hotplug transition/flag
fixes) passed 2,328 workspace tests, 526 release tests, verify (f44c15b0) and
20/20 Q35 matrix. Next: ACPI AML Index/Package, _PRT overflow, serial8250
autoconfig_irq restore, and main.rs probe_irq_off/PRES bitmask fixes.
General socket/sysfs, heterogeneous AP, full RCU/IRQ/online, missing MADT,
type-2 and the other SMP gates remain open.

```sh
python3 tools/tests/context.py smp kernel/rcu/rcu_segcblist.c:607-638 rust/mm/slub/src/rcu.rs:582-660 rust/mm/slub/tests/smp_offline_owner.rs:640-750
```

Jobs: docs/engineering/job-delivery.md.
