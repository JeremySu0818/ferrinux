# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

NPROC `c0304329…`/`ef69b96b…`: initial geometry DIFF-FAIL (reference 7881,
Rust 8030); reservation geometry unresolved. Evidence:
`docs/evidence/smp-locking/nproc-order-final-20261231/` and
`docs/evidence/smp-locking/nproc-mutation-20261231/`.

VT8237 `a3170006…`: live/RESUME_EARLY open. Ctime `7ddb22fa…`: bounded
metadata/ctime differentials pass (`docs/evidence/smp-locking/initramfs-ctime-20261231/`).
Initramfs no-init `a4be4d86…` and truncation `2e7d3817…` pass bounded
live differentials. Workspace-exact 2530, build `fc8ca82ef4ea`, Q35
`abe375a7b5b5` (20/20, no retries). Evidence:
`docs/evidence/smp-locking/initramfs-noinit-20261231/` and
`docs/evidence/smp-locking/initramfs-truncation-20261231/`.

Credentials/routes partial. Open: user namespaces, runtime NPROC/sysctl,
route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs, kobject lifetime/names,
dynamic SLUB, `krealloc`, and initramfs general VFS, decompression, and full
no-init/root mount paths. General rootfs/VFS, full stat inode identity, and
general parity remain open.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
