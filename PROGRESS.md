# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Earlier verified units and raw evidence remain under
`docs/evidence/smp-locking/`; the missing-MADT control remains partial.

Committed `a9fd8023`: late MPC/no-IO-APIC; workspace `2c0138d6fc7c`
(2,232), matrix `f6a86c918480` 20/20; disabled CPU3 hot-add open.
Evidence: `docs/evidence/smp-locking/late-mpc-20261230/`.

Committed `e551e6f2`: repeated LAPIC/topology warnings; workspace
`ba4307754bca` (2,234), image `7044a554…`, matrix `5690d58c78d0` 20/20.
Full C warning stacks/registers open.  Evidence:
`docs/evidence/smp-locking/repeated-warnings-20261230/`.

Committed `7c8f8613`: late-MPC unknown-entry dump; workspace `f24adde8b1b9`
(2,236), image `f64f3108…`, matrix `8ae9866bc59f` 20/20; all 13 rows match
and shutdown.  Evidence: `docs/evidence/smp-locking/mpc-unknown-20261230/`.

Committed `356a0eb3`: default MPS/no-IRQ and EISA/SCI fixes; workspace9
2,242 tests; build `02bc7131d53f`, image `36b3bdf0…`, matrix `b0ce23ba22df`
20/20.  Type-1/3–7/no-IRQ controls match; type-2/other SMP gates open.
Evidence: `docs/evidence/smp-locking/mpc-default-20261230/`.

Commit `128ce13b`: no-MCFG build `2ef604434591`, workspace `b9b285d86524`
(2,249), matrix `084e53887b3d` (20/20), image `765958b3…`; direct type-1
matches. Early removal and ACPI enable-fail mismatches remain. Type-2/other
SMP gates open. Evidence: `docs/evidence/smp-locking/firmware-desc-pc-20261230/no-mcfg/`.

Disabled-PCI `disabled-pci10-20261230`: 2,256 tests, image `3ab31d87…`,
matrix `0d3ef364ff40` 20/20; final quirks reached. Other SMP gates open.
`docs/evidence/smp-locking/acpi-enable-disable-20261230/`.

Committed `96fc6b4e`: workspace `c4ee7c64d335` (2,265), image `f3044d5f…`;
PC `/init`; matrix `500a69843afb` 20/20.

Early admission: workspace 2,268; image `58250b01…`; matrix `3796b3c2e2bd` 20/20.
SLUB RCU bridge: workspace 2,270; image `21ac9765…`; matrix `4a0ac5e7ab6d` 20/20.
Uevent/MODALIAS: partial platform/single-HID transport; image `ed25dcae…`,
workspace 2,275 and matrix `08788e927025` 20/20. CPU/PCI/auxiliary and multi-ID
ACPI/OF MODALIAS, general socket/sysfs, RCU/IRQ/online, early timing and type-2
remain open.  `docs/evidence/smp-locking/`.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/smpboot.c:1349-1372 rust/mm/slub/src/cpuhp.rs:562-665 rust/drivers/base/tests/cpu_hotplug.rs:177-296
```

Jobs: docs/engineering/job-delivery.md.
