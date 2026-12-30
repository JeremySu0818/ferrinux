# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

The pinned 69-file audit and earlier allocator, ACPI, PCI, serial, uevent, and
netlink units remain partially integrated; their evidence is under
`docs/evidence/`. Netlink options through `SO_MAX_PACING_RATE` passed their
workspaces and 20/20 Q35 matrices. The bounded `NETLINK_LIST_MEMBERSHIPS` unit
adds separate `ngroups` state and exact list snapshot/length behavior. Image
`60712cfb916446d7c2d814b45529a35cc71a67a45cd16e2e3af1919508d6de2c` passes
`xtask verify`; workspace job `b7c764bf7265` passed **2,378 tests** with zero
failures/ignored cases; the complete live differential is **DIFF-PASS** at 794
bytes per side; matrix job `a66b159e2fa0` passed **20/20** with one permitted
`flag512` PIT retry. Evidence: `docs/evidence/smp-locking/netlink-list-20261231/`.

Open: CRNG, allocation fallback/failure injection, listener RCU, general
socket/sysfs, SO_PRIORITY credentials, exact SO_RCVBUF/runtime sysctls and
qdisc/FQ, heterogeneous AP, full RCU/IRQ/online/SMP, MADT, type-2 IRQ0 and its
raw-NULL mismatch, DMA/SCSI, arbitrary kernfs names, and other SMP gates. No
general socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP parity is
claimed. Next bounded milestone: `NETLINK_CAP_ACK` boolean state/get and
error-ACK capping; EXT_ACK TLVs and the other gates remain open.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
