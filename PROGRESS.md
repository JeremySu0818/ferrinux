# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

Initial-namespace credentials through `setregid` pass on image `bc6feb26…`
(evidence `docs/evidence/smp-locking/setregid-20261231/`: workspace 2432,
matrix 20/20). User namespaces, exec, ucounts/LSM/audit, general mappings,
deferred console offload/IRQ, and runtime/SMP parity remain open.

Busy-poll options: `4a7971d3…`, 2434 workspace tests, matrix 20/20.
SO_MARK: `260f0091…`; matrix 20/20, no retries.
SO_SNDBUFFORCE: `4a4b7392…`; matrix 20/20, no retries.

Route/deferred (partial): image `5b36a0fb…` implements dynamic RTM_SETLINK/ACK
storage, MAC/XDP warnings, deferred printk, and real `nanosleep`. Final
differentials, 2444 workspace tests, and matrix `5b4612a639bd` (20/20, no
retries) pass. Evidence: `docs/evidence/smp-locking/route-deferred-20261231/`.
RAR0/MMIO, broader route/scheduler/SMP gates remain open; `setreuid` also
needs `set_user`/ucounts and `prepare_creds`/LSM prerequisites.

Earlier netlink/MPC/allocator units remain partial; `krealloc` ownership is
open. Gates: CRNG, allocation/RCU, socket/sysfs, sysctls/qdisc, SMP/IRQ/online,
MADT IRQ0, DMA/SCSI, kernfs names, dynamic SLUB registry. No general
socket/sysfs, CRNG, or SMP parity is claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
