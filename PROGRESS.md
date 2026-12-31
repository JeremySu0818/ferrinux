# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

NPROC `c0304329…`/`ef69b96b…` preserve runtime limits; exact initial geometry
remains DIFF-FAIL (reference 7881, Rust 8030), with cross-image reservation
geometry unresolved. Evidence: `docs/evidence/smp-locking/nproc-order-final-20261231/`
and `docs/evidence/smp-locking/nproc-mutation-20261231/`.

VT8237 `a3170006…` is committed; its live/RESUME_EARLY gate remains open.
Bounded hardlink parser image `f021092c…` passes workspace `698bc60fe8d9`
(2511), Q35 `6cdcd283f638` (20/20), and build/verify `fe055f608c01`. Live
rootfs `stat`/`open`/`read` remains DIFF-FAIL (reference `3bb166a17d52`, Rust
`07ce2a7dc1ca`); earlier `edb19e97…` receipts are under
`docs/evidence/smp-locking/initramfs-hardlink-20261231/attempts/pre-identity-review/`.

Credentials/routes remain partial. Open: user namespaces, runtime NPROC/sysctl,
route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs, kobject lifetime/names,
dynamic SLUB, `krealloc`, and initramfs live-rootfs hardlink, truncation,
decompression, and no-init paths. No general socket/sysfs/CRNG/SMP parity is
claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
