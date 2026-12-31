# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Earlier units are partial; bounded evidence: `docs/evidence/`.

Open: CRNG, allocation/listener-RCU, general socket/sysfs, SO_PRIORITY credentials,
exact SO_RCVBUF/runtime sysctls/qdisc, heterogeneous AP, full RCU/IRQ/online/SMP,
MADT/type-2 IRQ0 raw-NULL mismatch, DMA/SCSI, arbitrary kernfs names, and other
SMP gates. No general socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP
parity is claimed. Committed as `ec0cfde1` (SO_DEVMEM_LINEAR/SO_DEVMEM_DMABUF).
Earlier bounded netlink units and evidence remain under `docs/evidence/smp-locking/`.
The bounded SO_DEVMEM_LINEAR/SO_DEVMEM_DMABUF image `7aacb8bc9397…` passes
`xtask verify`; workspace exercise passed 2,406 tests; live DIFF-PASS is 363
bytes per side; matrix passed 20/20 with no retries. Evidence:
`docs/evidence/smp-locking/netlink-devmem-unsupported-20261231/`; timeout probe:
`docs/evidence/smp-locking/timeout-producer-20261231/`. Kobject matrix revalidated 20/20; kernfs name/lifetime storage remains open; no refcount substitution.
SO_RCVTIMEO/SO_SNDTIMEO negative-second logging remains blocked: the task
model has PID but no comm/exec producer, and net_ratelimit lacks persistent
state, jiffies, and locking. The credential audit also found only test/model
`Cred` values, no live current-credential/user-namespace producer for
SO_PRIORITY/SO_DEBUG. Next: establish those producers; no hard-coded log or
parity is claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
