# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

Bounded initial-namespace credential transitions, including `setresuid`, are
implemented on image `05f9c2cb…`: per-task IDs/capabilities, saved-ID and
failure atomicity, and live socket options pass. Evidence:
`docs/evidence/smp-locking/setresuid-20261231/` (matrix job 229bfd8e21c5:
20/20, all boots attempt 1). User namespaces, exec and `setresgid`/`getres*`
transitions, `prepare_creds`/ucounts, LSM/audit, deferred reset/IRQ, and general
runtime/SMP parity remain open.

Earlier bounded netlink/MPC and allocator units remain partial; large `krealloc`
is model-only with old-free/dual-error ownership open. Other open gates: CRNG,
allocation/listener-RCU, general socket/sysfs, exact SO_RCVBUF/runtime sysctls/qdisc,
heterogeneous AP, full RCU/IRQ/online/SMP, MADT/type-2 IRQ0 raw-NULL mismatch,
DMA/SCSI, arbitrary kernfs names, and dynamic SLUB registry. No general
socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP parity is claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
