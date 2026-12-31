# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

NPROC `c0304329…`/`ef69b96b…`: initial geometry DIFF-FAIL (reference 7881,
Rust 8030); reservation geometry unresolved. Evidence:
`docs/evidence/smp-locking/nproc-order-final-20261231/` and
`docs/evidence/smp-locking/nproc-mutation-20261231/`.

VT8237 `a3170006…`: live/RESUME_EARLY open. Ctime `7ddb22fa…`: bounded
metadata/ctime differentials pass (`docs/evidence/smp-locking/initramfs-ctime-20261231/`).
Anonymous-bdev final `61c3b99f…`: workspace `6553c88cacf5` (2519), build
`51a75432e2e7`, verify passed, live `dev=3` matches, Q35 `6e33e9d30727`
(20/20, no retries). Evidence: `docs/evidence/smp-locking/initramfs-anon-bdev-20261231/`.

Credentials/routes partial. Open: user namespaces, runtime NPROC/sysctl,
route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs, kobject lifetime/names,
dynamic SLUB, `krealloc`, and initramfs write modes, truncation, decompression,
and no-init paths. General rootfs/VFS, full stat inode identity, and general
parity remain open.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
