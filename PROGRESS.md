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
PCI config/PIRQ and PIIX probe, timing and packet repairs passed 2,319
tests, 74 release cases, verify and Q35 20/20. PC matched both IDENTIFY
blocks and SET FEATURES. See the same review README for limits.
Type 2 lacks IRQ0 cfg and a general fault path. SLUB ownership and retry
passed 2,322 workspace tests, 400 release tests, verify, PC and Q35 20/20.
Next trace IRQ delivery and CPU offline through RCU. Full review still open.
Prior CPU, netlink and ACPI evidence remains under docs/evidence/smp-locking/.
General socket/sysfs, heterogeneous AP, full RCU/IRQ/online, missing MADT,
type-2 and the other SMP gates remain open.

```sh
python3 tools/tests/context.py smp mm/slub.c:6521-6539 rust/mm/slub/src/defer.rs:517-538 rust/mm/slub/tests/defer_tests.rs:287-299
```

Jobs: docs/engineering/job-delivery.md.
