# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Earlier units are partial; bounded evidence: `docs/evidence/`.

Open: CRNG, allocation/listener-RCU, general socket/sysfs, SO_PRIORITY credentials,
exact SO_RCVBUF/runtime sysctls/qdisc, heterogeneous AP, full RCU/IRQ/online/SMP,
MADT/type-2 IRQ0 raw-NULL mismatch, DMA/SCSI, arbitrary kernfs names, and other
SMP gates. No general socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP
parity is claimed. Committed as `fbfb4f4c` (SO_ZEROCOPY/SO_TXREHASH). Earlier
bounded netlink units and evidence remain under `docs/evidence/smp-locking/`.
The bounded SO_RESERVE_MEM candidate image `0357d5024905…` passes
`xtask verify`; its workspace exercise passed 2,400 tests; live DIFF-PASS is
841 bytes per side; the pinned-QEMU matrix passed 20/20 with no retries.
Evidence: `docs/evidence/smp-locking/netlink-reserve-mem-20261231/`.
SO_RCVTIMEO/SO_SNDTIMEO negative-second logging is blocked on a live
current-task comm/PID and rate-limit producer. Next: review and commit this
bounded unit, then evaluate another unblocked option; remaining socket and
SMP gates stay open.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
