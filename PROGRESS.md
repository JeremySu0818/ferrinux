# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; active `smp` is `recheck` and blocks `workers`.

NPROC remains DIFF-FAIL: reference 7881 versus Rust 8029 on `53da317a…` (older candidates 8030); reservation geometry is unresolved. Next: trace the remaining producers and keep DIFF-FAIL open. Mem trim `53da317a…`: workspace `5c74051ec273` passed 2,532, build/verify `ee1e78f963c6`, Q35 `e63b8a7c2f2f` passed 20/20 with no retries. Evidence: `docs/evidence/smp-locking/memblock-trim-20261231/`; earlier NPROC evidence is in `nproc-order-final-20261231/` and `nproc-mutation-20261231/`.

VT8237 `a3170006…`: live/RESUME_EARLY open. Ctime `7ddb22fa…`, no-init `a4be4d86…`, and truncation `2e7d3817…` retain their bounded passing differentials under `docs/evidence/smp-locking/`.

Credentials/routes are partial. Open: user namespaces, runtime NPROC/sysctl, route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs, kobject lifetime/names, dynamic SLUB, `krealloc`, general VFS/stat/rootfs, and full no-init/root mount paths.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
