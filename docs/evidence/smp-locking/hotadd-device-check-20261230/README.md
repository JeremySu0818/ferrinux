# Bounded CPU hot-add device-check repair — 2026-12-30

## Scope and result

The candidate implements the pinned event-1 (`ACPI_NOTIFY_DEVICE_CHECK`)
path for the QEMU CPU fixture without treating a firmware-only slot as a
native CPU:

- notification admission validates the actual DSDT processor object rather
  than `F13_HOTPLUG.nr_cpus`;
- Processor declarations retain their real `proc_id`;
- `_MAT` is decoded before the MADT fallback, and the topology lookup follows
  `topology_hotplug_apic` failure checks;
- a failed LAPIC mapping emits `ACPI: Unable to map lapic to logical cpu
  number` and completes with `_OST` source 1/status 0, matching the pinned
  attach-error suppression;
- PRES synchronization no longer grows the native topology for an
  out-of-range firmware slot.

A successful topology lookup is deliberately `HotaddUnsupported`: registration,
_PDC/driver binding, and the online transition are not committed or reported as
completed. This is a bounded failure-path repair, not full CPU hot-add support.

## Verified candidate

- Base HEAD: `5413710df85b86182d176ca10815f564ab3dd957`.
- Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256
  `b57d2ab80ac613892fb5b149fa2b8cf10e62c6194bbce7b5751e5e69144d9c47`.
- Build/verify: `hotadd-device-check-final-20261230` passed;
  `payload-build-record.json` is preserved here.
- Workspace job `846f25b9597c`: exit 0; raw log has 2,175 passed, 0 failed,
  0 ignored, and `Exit 0`. The log lists the seven staged Rust blob IDs and
  the reference pin. `RUN.log.gz`, `RUN.log`, and `workspace-job.json` are
  preserved.
- Release profile for `acpi-parse` and `drivers-base`: 265 passed, 0 failed,
  0 ignored (`release-tests.log`).
- Final Clippy runs for all three touched crates exited 0. The kernel warning
  multiset is unchanged from the pre-change log (38 warnings); the base crate
  is clean. `cargo fmt --check -p kernel-x86-64` and the focused base rustfmt
  checks pass.

## Differential probes

Fresh slot, `SMP=3,maxcpus=4 CORE_ID=3`:

```sh
SMP=3,maxcpus=4 CORE_ID=3 \
  KERNEL=/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin \
  python3 qmp_cpu_add_clean.py
SMP=3,maxcpus=4 CORE_ID=3 \
  KERNEL=/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage \
  python3 qmp_cpu_add_clean.py
```

Both implementations emit `ACPI_DEVICE_OST` with `source=1,status=0` and the
same LAPIC diagnostic. In Rust, before and after insertion, `cpu_possible`,
`cpu_present`, and `F21_ONLINE` remain `0x7`; `nr_cpus` remains 3 and CPU 3's
model flags remain zero. The raw QMP/serial logs are `rust-fresh-slot.log`,
`rust-fresh-slot-serial.log`, `reference-fresh-slot.log`, and
`reference-fresh-slot-serial.log`. `layout_hotadd.rs` and its output record the
field offsets used for the independent state reads.

Normal four-CPU removal also matches: `_OST` status sequence 132 then 0 and
the same remaining QMP CPU set. See `rust-removal.log` and
`reference-removal.log` with their serial logs.

Remove-then-reinsert was attempted in both disposable VMs. Both QEMU processes
abort with `qemu-rc -6` before a `device_add` response; these logs do not
establish a guest-side reinsert result and remain an open control limitation.

## Matrix

Job `ad8666fbff91` exited 0. `matrix.log` reports `pass=20 fail=0 (of 20)`;
all eight boots reached the model on attempt 1. All 20 comparison files are
`DIFF-PASS`, and all eight metadata files name the immutable image hash above.
The complete raw directory is preserved as `matrix-logs.tar.gz`; the job
receipt is `matrix-job.json`.

## Remaining gates

Successful hot-add registration/online transition, permanent production
`call_rcu` generation and migration through a live XArray/SLUB caller,
online-capable possible-but-not-present topology, general AML forms,
`maxcpus>4`, real scheduler/IRQ interleaving, and W+X parity remain open.
The active `smp` obligation remains `recheck`.
