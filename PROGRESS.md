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
matrix `e7c76be79183` 20/20 (one permitted PIT retry). The bounded autobind
fallback retries unique negative IDs with safe wraparound; focused tests pass
31/31. Normalized image `853d27db…` passes verify; workspace `8edcbd94ca62`
passes 2,354 tests; live autobind/unicast is `DIFF-PASS`; matrix `52bdd7b3213e`
passes 20/20.
Randomized CRNG parity remains open. Getname image `f2b49b01…` passes verify;
workspace `7bb66eb50504` passes 2,355 tests; live getname/autobind differentials
pass; matrix `a92caa618e22` passes 20/20. Remaining gates: large datagrams, general
socket/sysfs, heterogeneous AP, full RCU/IRQ/online, missing MADT, type-2 IRQ0
cfg discrepancy, DMA/SCSI and other SMP gates.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
