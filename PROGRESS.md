# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Earlier units are partial; bounded evidence: `docs/evidence/`.

Open: CRNG, allocation/listener-RCU, general socket/sysfs, SO_PRIORITY credentials,
exact SO_RCVBUF/runtime sysctls/qdisc, heterogeneous AP, full RCU/IRQ/online/SMP,
MADT/type-2 IRQ0 raw-NULL mismatch, DMA/SCSI, arbitrary kernfs names, and other
SMP gates. No general socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP
parity is claimed. Committed as `ef583a80` (SO_TIMESTAMP/SO_TIMESTAMPNS). Earlier bounded
netlink units and evidence remain under `docs/evidence/smp-locking/`. The
SO_INCOMING_CPU candidate image `8d1c201e3997…` passes `xtask verify`; workspace
`f2a57df3f18e` passed 2,397 tests; live DIFF-PASS is 658 bytes per side; matrix
`f6aee4098b02` passed 20/20 with no retries. Next: evaluate another unblocked
socket option; reuseport scheduling and other gates stay open.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
