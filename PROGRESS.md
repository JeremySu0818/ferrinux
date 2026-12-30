# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Earlier units remain partially integrated; evidence is under `docs/evidence/`.
NO_ENOBUFS image `ba341b4c…` passes `xtask verify`; workspace `b9b547831906`
passed 2,387 tests and live DIFF-PASS is 1,617 bytes per side. Matrix
`99097cc7f767` passed 20/20 (one reg256 PIT retry); failed `556bcfa22a34` is
archived.

Open: CRNG, allocation fallback/failure injection, listener RCU, general
socket/sysfs, SO_PRIORITY credentials, exact SO_RCVBUF/runtime sysctls and
qdisc/FQ, heterogeneous AP, full RCU/IRQ/online/SMP, MADT, type-2 IRQ0 and its
raw-NULL mismatch, DMA/SCSI, arbitrary kernfs names, and other SMP gates. No
general socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP parity is
claimed. Committed as `6784a398`. SO_RXQ_OVFL image `933c6534…` passes
`xtask verify`; workspace `c31e78546d28` and a full release run passed 2,388
tests; live DIFF-PASS is 542 bytes per side; matrix `cf888395b975` passed 20/20.
Next: finalize and commit this bounded unit; overflow ancillary delivery and the
other gates stay open.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
