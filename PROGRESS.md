# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

NPROC `c0304329…`/`ef69b96b…` preserve runtime limits; exact initial geometry
remains DIFF-FAIL (reference 7881, Rust 8030), with cross-image reservation
geometry unresolved. Evidence: `docs/evidence/smp-locking/nproc-order-final-20261231/`
and `docs/evidence/smp-locking/nproc-mutation-20261231/`.

VT8237 `a3170006…` is committed; its live/RESUME_EARLY gate remains open.
Ctime `7ddb22fa…`: workspace `09fdfbe53dc1` (2515), Q35 `ddda47942cd9`
(20/20), build/verify `9f02f510b7a0`. Hardlink, file/socket, uid/gid/mtime,
block, and live-ctime differentials pass with timing tolerance. `dev`, write
modes, and general rootfs parity remain open; evidence:
`docs/evidence/smp-locking/initramfs-ctime-20261231/README.md`.
Anonymous-bdev trace `docs/evidence/smp-locking/anon-bdev-trace-20261231/` records
reference mount-order `rootfs` `dev=3`; Rust still reports `dev=0` because the
real superblock/mount/anonymous-bdev producers are missing. Next is a real
allocator/mount producer or another bounded VFS gap, not a hard-coded `dev=3`.

Credentials/routes remain partial. Open: user namespaces, runtime NPROC/sysctl,
route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs, kobject lifetime/names,
dynamic SLUB, `krealloc`, and initramfs dev/write-mode, truncation,
decompression, and no-init paths. No general socket/sysfs/CRNG/SMP parity is
claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
