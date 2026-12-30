# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Verified local units:
- `0e9ba1d0`: initrd scan; 2,199 tests; matrix `29f182ec8959` 20/20 (one PIT
  retry; failed `18405dbe2813` preserved).
- `da7797b3`: duplicate MADT; 2,201 tests; matrix `92a69727d62d` 20/20;
  missing-MADT fallback open.
- `c8241849`: `_PDC`; 2,202 tests; matrix `6688012c89c5` 20/20; idle/namespace/
  Xen gates open.
- `297d7e69`, `f6a58168`: committed PIC/UP units; final3 matrix `661839538a6a`
  20/20; evidence `docs/evidence/smp-locking/mps-pic-20261230/final3-matrix/`.
  The missing-MADT control remains partial.

Committed `a9fd8023`: late MPC/no-IO-APIC path; workspace `2c0138d6fc7c`
(2,232 tests), matrix `f6a86c918480` (20/20), image `e147c9e1…`; disabled CPU3
hot-add remains open.  Evidence: `docs/evidence/smp-locking/late-mpc-20261230/`.

Committed `e551e6f2`: repeated LAPIC/topology warning state; workspace
`ba4307754bca` (2,234 tests), image `7044a554…`, matrix `5690d58c78d0` (20/20).
Full C warning stack/register dumps remain open.  Evidence:
`docs/evidence/smp-locking/repeated-warnings-20261230/`.

Committed unit `7c8f8613` implements the late-MPC unknown-entry dump.
Workspace `f24adde8b1b9` passed 2,236 tests; image `f64f3108…` passed verification;
matrix `8ae9866bc59f` passed 20/20.  The four-vCPU unknown-entry dump matches all
13 rows and shuts down.  Evidence: `docs/evidence/smp-locking/mpc-unknown-20261230/`.

Committed `356a0eb3`: default MPS/no-IRQ construction and EISA/SCI fixes;
workspace9 2,242 tests; final build `02bc7131d53f`, image `36b3bdf0…`; final
matrix `b0ce23ba22df` 20/20.  Type-1/3/4/5/6/7/no-IRQ/normal controls match;
type 2 mismatch and other SMP gates stay open.  Evidence:
`docs/evidence/smp-locking/mpc-default-20261230/`.

Commit `128ce13b`: no-MCFG build `2ef604434591`, workspace `b9b285d86524`
(2,249), matrix `084e53887b3d` (20/20), image `765958b3…`; direct type-1
matches. Early removal and ACPI enable-fail mismatches remain. Type-2/other
SMP gates open. Evidence: `docs/evidence/smp-locking/firmware-desc-pc-20261230/no-mcfg/`.

offline: 2,251 tests; build `911f4c37f2d4`, matrix `a9d7c5525954`
20/20. F21 ordering/full RCU/uevent and ACPI enable-fail remain open.
`docs/evidence/smp-locking/device-offline-20261230/`.

```sh
python3 tools/tests/context.py smp drivers/base/core.c:4247-4325 rust/drivers/base/src/devcore.rs:476-573 rust/drivers/base/tests/cpu_hotplug.rs:177-296
```

Jobs: docs/engineering/job-delivery.md.
