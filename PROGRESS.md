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
parity is claimed. Committed as `42805f34`. `SO_RCVMARK` image `328130197e53…`
passes `xtask verify`; workspace `b4b712f89b37` passed 2,391 tests; live
DIFF-PASS is 540 bytes per side; matrix `3f48ba6866e6` passed 20/20 with no
retries. `SO_RCVPRIORITY` image `a9e4fa9c…` passes `xtask verify`; workspace
`d15e78036587` passed 2,392 tests; live DIFF-PASS is 548 bytes per side; matrix
`6273ee71f5d8` passed 20/20 with no retries. `SO_BUF_LOCK` image
`f5ff05fa…` passes `xtask verify`; workspace
`a581ed44b2c2` passed 2,393 tests; live DIFF-PASS is 980 bytes per side; matrix
`8e66facea7db` passed 20/20 with no retries. Next: evaluate another unblocked
option; buffer-lock enforcement, other `sk_userlocks` producers and other gates
stay open.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
