# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; active `smp` is `recheck` and blocks `workers`.

NPROC DIFF-FAIL: earlier reference 7881 versus Rust 8029 on `72dae221…`; the 64-token reference reports 7880 while growth candidate `0e1dc669…` reports 8029. Reservation geometry is unresolved.

Region growth `0e1dc669…`: dynamic replacement arrays pass six focused tests, workspace `550be4d7ca1c` (2,540 tests), and Q35 `c96ae2af549b` (20/20, no retries). Producer/failure witnesses are preserved. Open: NPROC/general geometry, slab/post-buddy paths, and the reference serial failure diagnostic. Evidence: `docs/evidence/smp-locking/memblock-region-growth-20261231/`.

Other bounded milestones: command-line `c0365831…` plus first/second allocation-failure witnesses, initcall blacklist `29137e8c…`, init options `72dae221…`, nosave/mem trim, and VT8237 `a3170006…` (RESUME_EARLY open). Evidence: `docs/evidence/smp-locking/`.

Credentials/routes are partial. Open: user namespaces, runtime NPROC/sysctl, route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs, kobject names, dynamic SLUB, `krealloc`, general VFS/stat/rootfs, and full no-init/root mount paths.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
