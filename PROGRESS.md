# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

Initial-namespace credentials through `setregid` pass on `bc6feb26…`
(evidence `docs/evidence/smp-locking/setregid-20261231/`; workspace 2432,
matrix 20/20). User namespaces, exec, general mappings, and runtime/SMP
parity remain open.

Final2 `setreuid` image `13776c26…` passes `xtask verify`, workspace 2461
tests (job `e6d6bdada950`), and the 42-line live DIFF-PASS (job `04ec2deace72`);
Q35 matrix job `b2bfad5e50ff` passed 20/20 (one `reg2048` PIT retry). Evidence:
`docs/evidence/smp-locking/setreuid-final2-20261231/`. Attempt-1 is historical.
NPROC producer is blocked on flag-aware memblock and brk/page-table state;
general LSM/audit, runtime NPROC/sysctl, and runtime/SMP parity remain open.

Busy-poll/SO_MARK/SO_SNDBUFFORCE: `4a7971d3…`/`260f0091…`/`4a4b7392…`;
matrix 20/20 (workspace 2434).

Route/deferred `5b36a0fb…` and RAR0 `49681702…` implement dynamic
RTM_SETLINK/ACK, deferred printk, real `nanosleep`, and RAR0 write/readback.
RAR0 has a 13-line DIFF-PASS, workspace 2468 tests, and matrix 20/20. Evidence:
`docs/evidence/smp-locking/route-rar0-20261231/`. Broader route/scheduler/SMP
gates remain open.

Earlier netlink/MPC/allocator units and `krealloc` remain partial. Open: CRNG,
allocation/RCU, socket/sysfs, sysctls/qdisc, SMP/IRQ/online, MADT IRQ0,
DMA/SCSI, kernfs node names, and dynamic SLUB registry. No general
socket/sysfs/CRNG/SMP parity is claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
