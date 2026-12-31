# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

NPROC `c0304329…`/`ef69b96b…` preserve runtime limits; exact initial geometry
remains DIFF-FAIL (reference 7881, Rust 8030), with cross-image reservation
geometry unresolved. Evidence: `docs/evidence/smp-locking/nproc-order-final-20261231/`
and `docs/evidence/smp-locking/nproc-mutation-20261231/`.

VT8237 `a3170006…` is committed; its live/RESUME_EARLY gate remains open.
Stat metadata `11f17e25…`: workspace `37c55e203201` (2515), Q35
`30da2f21f096` (20/20), build/verify `a151cef21075`. Hardlink, file/socket,
uid/gid/mtime, and block differentials pass. `dev`, live `ctim`, write modes,
and general rootfs parity remain open; evidence:
`docs/evidence/smp-locking/initramfs-stat-metadata-20261231/README.md`.

Credentials/routes remain partial. Open: user namespaces, runtime NPROC/sysctl,
route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs, kobject lifetime/names,
dynamic SLUB, `krealloc`, and initramfs dev/ctime/write-mode, truncation,
decompression, and no-init paths. No general socket/sysfs/CRNG/SMP parity is
claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
