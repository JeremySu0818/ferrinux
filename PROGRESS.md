# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Earlier units remain partially integrated; evidence is under `docs/evidence/`. `NETLINK_LIST_MEMBERSHIPS`
passed image `60712cfb…` (2,378 tests; matrix `a66b159e2fa0`), `NETLINK_CAP_ACK`
passed image `dac90fee…` (2,380 tests; matrix `4e84855d8fe0`), and bounded
`NETLINK_EXT_ACK` passed image `ab13d11c…`, workspace `8d10d3495ad8` (2,382
tests), four-scenario DIFF-PASS at 1,517 bytes per side, and matrix `c6f42b59dc15`
(20/20, no retries). The bounded `NETLINK_NO_ENOBUFS` candidate image `ba341b4c…` passes
`xtask verify`; final workspace `b9b547831906` passed 2,387 tests and live
DIFF-PASS is 1,617 bytes per side. Matrix `99097cc7f767` passed 20/20 (one
reg256 PIT retry); failed `556bcfa22a34` is archived. Details are in
`docs/evidence/smp-locking/`.

Open: CRNG, allocation fallback/failure injection, listener RCU, general
socket/sysfs, SO_PRIORITY credentials, exact SO_RCVBUF/runtime sysctls and
qdisc/FQ, heterogeneous AP, full RCU/IRQ/online/SMP, MADT, type-2 IRQ0 and its
raw-NULL mismatch, DMA/SCSI, arbitrary kernfs names, and other SMP gates. No
general socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP parity is
claimed. Next: finalize and commit the bounded `NETLINK_NO_ENOBUFS` unit;
general EXT_ACK and the other gates stay open.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
