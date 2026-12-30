# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Range 6b737a8e..3dceac08 inventoried, partial review ongoing.
Netlink skb length, ACK, peek, nonblocking and init memory fixes passed
2,298 tests, verify, 20/20 Q35 and a live short-peek differential.
See docs/evidence/smp-locking/review-85-20261230/README.md.
IDA retry and per-HID cleanup passed 2,302 tests, 301 release tests, verify,
20/20 Q35 and a 507-operation comparison with the saved pinned output.
Live removal, allocator policy and SMP remain open. All 244 original
untracked records are preserved in the two archives indexed in the review.
Next audit IRQ0 cfg ownership through type-2 setup and the SLUB delivery
callers. Full outstanding review scope is listed in the review README.
Prior CPU, netlink and ACPI evidence remains under docs/evidence/smp-locking/.
General socket/sysfs, heterogeneous AP, full RCU/IRQ/online, missing MADT,
type-2 and the other SMP gates remain open.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/apic/io_apic.c:2064-2087 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:2819-2845 rust/arch/x86/kernel/mpparse/tests/default_mpc.rs:152-174
```

Jobs: docs/engineering/job-delivery.md.
