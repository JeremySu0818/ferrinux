# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Earlier units are partial; bounded evidence: `docs/evidence/`.

Open: CRNG, allocation/listener-RCU, general socket/sysfs, SO_PRIORITY credentials,
exact SO_RCVBUF/runtime sysctls/qdisc, heterogeneous AP, full RCU/IRQ/online/SMP,
MADT/type-2 IRQ0 raw-NULL mismatch, DMA/SCSI, arbitrary kernfs names, and other
SMP gates. No general socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP
parity is claimed. Committed as `a1f7df9a` (SO_LOCK_FILTER). Earlier bounded
netlink units and evidence remain under `docs/evidence/smp-locking/`. The
SO_SELECT_ERR_QUEUE candidate image `464faadbc259…` passes `xtask verify`;
workspace `b84a22c6e999` passed 2,395 tests; live DIFF-PASS is 619 bytes per
side; matrix `51c2c3136872` passed 20/20 with no retries. Next: evaluate
another unblocked socket option; error-queue delivery and other gates stay open.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
