# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

Bounded initial-namespace credential transitions, including `setresuid`,
`setresgid`, `getresuid`/`getresgid`, `setfsuid`/`setfsgid`, and `setregid`, are
implemented on image `bc6feb26…`: per-task IDs/capabilities, saved-ID and failure
atomicity, ordered partial writes, and live socket options pass. Evidence:
`docs/evidence/smp-locking/setregid-20261231/` (workspace 069f0e6d073d:
2432 passed; matrix bba605391313: 20/20, no retries). User namespaces, exec,
`prepare_creds`/ucounts, LSM/audit, general user-memory mappings beyond the init
ELF/stack, deferred reset/IRQ, and general runtime/SMP parity remain open.

Busy-poll options: `4a7971d3…`, 2434 workspace tests, matrix 20/20.
SO_MARK: `260f0091…`; matrix 20/20, no retries.

Earlier netlink/MPC and allocator units remain partial; large `krealloc`
is model-only with old-free/dual-error ownership open. Open gates: CRNG,
allocation/listener-RCU, general socket/sysfs, exact SO_RCVBUF/runtime sysctls/qdisc,
heterogeneous AP, full RCU/IRQ/online/SMP, MADT/type-2 IRQ0 raw-NULL mismatch,
DMA/SCSI, arbitrary kernfs names, and dynamic SLUB registry. No general
socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP parity is claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
