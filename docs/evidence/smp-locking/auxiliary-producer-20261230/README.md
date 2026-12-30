# Auxiliary producer reachability probe — 2026-12-30

Status: **read-only differential evidence; no implementation or gate closure**.
The active `smp` obligation remains `recheck`, and auxiliary MODALIAS remains an
open obligation.

## Pinned input and source trace

The reference checkout is Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Its configuration has `CONFIG_AUXILIARY_BUS=y` and `CONFIG_ACPI_VIDEO=y`.
`drivers/acpi/scan.c:2275-2301` contains `acpi_create_video_bus_device`, which
creates an auxiliary device named `acpi.video_bus.<id>`; it is called from
`acpi_default_enumeration` only when `device->pnp.type.backlight` is set
(`drivers/acpi/scan.c:2341-2346`). That flag is set by
`acpi_is_video_device` (`drivers/acpi/scan.c:1360-1385`) when the firmware
object exposes video capabilities.

This is a possible producer, not evidence that the fixed Q35 machine has one.
The Rust tree still has no auxiliary device producer or uevent implementation;
no synthetic device was added for this probe.

## Disposable reference boot

A static C initramfs mounted sysfs and listed
`/sys/bus/auxiliary/devices` and `/sys/bus/acpi/devices`, reading each entry's
`uevent` and `modalias`. It was built only under `/tmp/opencode` and booted with
the pinned reference kernel and QEMU 11.1.4 in the standard disposable Q35
configuration:

```sh
timeout --signal=TERM 90s \
  /home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  -machine q35 -cpu qemu64 -m 2048 -smp 4 \
  -kernel /home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage \
  -initrd /tmp/opencode/aux-probe-initramfs.cpio.gz \
  -append 'console=ttyS0 panic=-1 nokaslr' \
  -device isa-debug-exit,iobase=0x501,iosize=0x04 \
  -nographic -no-reboot
```

The raw serial output is preserved byte-for-byte as `reference.log.gz`;
the probe source is `probe.c`.
The observed result was QEMU exit `0`, `AUXPROBE:done`, and a normal ACPI S5
power-down. `AUXDIR /sys/bus/auxiliary/devices` had no `AUXENT` entries. The
ACPI list contained no `LNXVIDEO` entry, and the boot log contained no
`Video Device` or `video_bus` message.

## Limit and next action

This establishes that the fixed Q35 reference boot did not expose or create an
auxiliary device at the userspace observation point. It does **not** establish
that auxiliary devices cannot be produced by another machine, configuration,
or hot-add path. Keep the live auxiliary differential gate open; do not use a
fixture-only device to claim production parity. The next actionable unit is
userspace sysfs/netlink delivery, while auxiliary production remains blocked on
a real reachable producer and its caller/configuration evidence.
