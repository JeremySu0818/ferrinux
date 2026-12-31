# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

Final NPROC milestone `c0304329…` implements flag-aware memblock reservations,
a dedicated brk arena/used-extent reservation, a pre-ACPI memblock snapshot, and
bounded NPROC `getrlimit`. It passes `xtask verify`, workspace 2478 tests (job
`5d90d795388a`), and Q35 matrix 20/20 (job `0348e1744672`). Exact probe is a
DIFF-FAIL: reference 7881 versus Rust 8030; cross-image reservation geometry is
unresolved. Evidence: `docs/evidence/smp-locking/nproc-order-final-20261231/`.

Earlier credential/route units remain partial: setregid `bc6feb26…`, setreuid
`13776c26…`, route/deferred `5b36a0fb…`, RAR0 `49681702…`. Open: user
namespaces, runtime NPROC/sysctl, route-cache, CRNG, RCU/IRQ/online/SMP,
socket/sysfs, kobject lifetime/names, dynamic SLUB registry, and `krealloc`.
No general socket/sysfs/CRNG/SMP parity is claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
