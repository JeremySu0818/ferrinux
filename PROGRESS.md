# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; active `smp` is `recheck` and blocks `workers`.

NPROC DIFF-FAIL: reference 7881 versus Rust 8029 on `29137e8c…`; geometry and dynamic RegionList growth remain open.

Command-line `c0365831…`: real saved/static buffers and consumer wiring; workspace `27fda5d88bdb` passed 2,532, build/verify `63c4f72f22ca`, Q35 `53d7834c3c71` passed 20/20 with no retries. Nosave `09ba408d…` and mem trim `53da317a…` retain their bounded verified milestones. Evidence: `docs/evidence/smp-locking/cmdline-alloc-20261231/`, `nosave-alloc-20261231/`, and `memblock-trim-20261231/`.

Initcall blacklist `29137e8c…`: consumer/Q35 pass (one PIT retry); RegionList/NPROC open. Evidence: docs/evidence/smp-locking/initcall-blacklist-alloc-final-20261231/.

VT8237 `a3170006…`: live/RESUME_EARLY open. Ctime `7ddb22fa…`, no-init `a4be4d86…`, and truncation `2e7d3817…` retain bounded passing differentials under `docs/evidence/smp-locking/`.

Credentials/routes are partial. Open: user namespaces, runtime NPROC/sysctl, route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs, kobject lifetime/names, dynamic SLUB, `krealloc`, general VFS/stat/rootfs, and full no-init/root mount paths.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
