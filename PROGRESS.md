# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Range 6b737a8e..3dceac08 full 69-file kernel audit and repairs complete. See
docs/evidence/smp-locking/review-85-20261230/README.md for details and limits.
Netlink/init (2,298), IDA/HID (2,302), 244 archived loose records, PCI/PIIX
(2,319 + PC trace), SLUB delivery (2,322), SLUB/RCU/CPUHP/XArray/cpudev
(2,328, f44c15b0) and ACPI AML Index/Package, _PRT overflow, serial8250
autoconfig_irq restore and PRES write-guard fixes (2,332 workspace, 376 release,
verify 9207dd23, 20/20 Q35) all passed. Scattered send/receive passed workspace
2,337/2,341 tests and matrices
`2b64e08d27d3`/`3ba714bf1de7` (20/20). Group `9c674eff` passed 2,349 tests and
matrix `e7c76be79183` 20/20 (one permitted PIT retry). Bounded autobind/getname/membership units pass focused tests through 36/36.
Membership/sendto/recvfrom images `1972f48b…`/`9514a3e1…`/`87c0f74f…`
pass verify; workspaces `86c9ef6810da`/`e46c05f61ce2`/`1e2db4c1965f`
pass 2,357 tests; live differentials pass; matrices `67d7ccbd1d13`/`001263f9a8be`
pass 20/20; matrix `f53b594e939f` passes 20/20. Membership repair preserves all 32
group bits. Large datagrams: image `2c624772…`, workspace
`059ba5188b8e` (2,359), 4 KiB DIFF-PASS, matrix `c69009b5ee06` (20/20);
evidence `docs/evidence/smp-locking/netlink-large-20261231/`.
Open: CRNG, allocation fallback/failure injection, listener RCU, socket/sysfs,
heterogeneous AP, RCU/IRQ/online, MADT, type-2 IRQ0, DMA/SCSI and other SMP gates.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
