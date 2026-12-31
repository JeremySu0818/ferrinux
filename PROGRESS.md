# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; active `smp` is `recheck` and blocks `workers`.

NPROC DIFF-FAIL: reference 7880 versus candidate `0e1dc669…` 8029 on the 64-token probe; reservation geometry is unresolved.

Region growth `0e1dc669…`: focused tests, workspace, and Q35 pass. NPROC/general geometry, slab/post-buddy paths, and the reference serial failure diagnostic remain open. Evidence: `docs/evidence/smp-locking/memblock-region-growth-20261231/`.

Unknown boot options `2f1582ce…`: build/verify, workspace 2,550, Q35 20/20 pass. Unknown messages match; quiet console and overflow termination differ. Initial stack argv/envp, handler errors, alloc failure, and termination remain open. Evidence: `docs/evidence/smp-locking/unknown-bootoptions-20261231/`.

Other bounded milestones: command-line `c0365831…`, initcall blacklist `29137e8c…`, init options `72dae221…`, nosave/mem trim, and VT8237 `a3170006…` (RESUME_EARLY open). Evidence: `docs/evidence/smp-locking/`.

Credentials/routes are partial. Open: user namespaces, runtime NPROC/sysctl, route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs, kobject names, dynamic SLUB, `krealloc`, general VFS/stat/rootfs, and full no-init/root mount paths.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
