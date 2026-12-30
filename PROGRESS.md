# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Earlier units are partial; evidence: `docs/evidence/`. NO_ENOBUFS
image `ba341b4c…` passes `xtask verify`; workspace `b9b547831906` passed 2,387
tests; live DIFF-PASS is 1,617 bytes; matrix `99097cc7f767` passed 20/20 (one
reg256 PIT retry); failed `556bcfa22a34` is archived.

Open: CRNG, allocation/listener-RCU, general socket/sysfs, SO_PRIORITY credentials,
exact SO_RCVBUF/runtime sysctls/qdisc, heterogeneous AP, full RCU/IRQ/online/SMP,
MADT/type-2 IRQ0 raw-NULL mismatch, DMA/SCSI, arbitrary kernfs names, and other
SMP gates. No general socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP
parity is claimed. Committed as `e946beff`. SO_WIFI_STATUS image `6dcd4c1d…` passes
`xtask verify`; workspace `1dfbb1532c1e` passed 2,389 tests (debug and release);
live DIFF-PASS: 548 bytes; matrix `a8529499c8d5` passed 20/20. Next: commit;
WiFi ancillary delivery and other gates stay open.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
