# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; active `smp` is `recheck` and blocks `workers`.

NPROC DIFF-FAIL: reference 7881 versus Rust 8029 on `72dae221…`; geometry and dynamic RegionList growth remain open.

Command-line `c0365831…`: saved/static buffers and consumer wiring pass; nosave/mem trim milestones retained. Evidence: `docs/evidence/smp-locking/`.

Initcall blacklist `29137e8c…`: consumer/Q35 pass (one PIT retry); RegionList/NPROC open. Evidence: docs/evidence/smp-locking/initcall-blacklist-alloc-final-20261231/.

Init options `72dae221…`: consumer/Q35 pass (no retries); RegionList/NPROC open. Evidence: docs/evidence/smp-locking/init-options-20261231/.

VT8237 `a3170006…`: live/RESUME_EARLY open. Ctime `7ddb22fa…`, no-init `a4be4d86…`, and truncation `2e7d3817…` retain bounded passing differentials under `docs/evidence/smp-locking/`.

Credentials/routes are partial. Open: user namespaces, runtime NPROC/sysctl, route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs, kobject lifetime/names, dynamic SLUB, `krealloc`, general VFS/stat/rootfs, and full no-init/root mount paths.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
