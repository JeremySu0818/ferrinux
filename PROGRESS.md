# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Verified local units:
- `0e9ba1d0`: initrd scan, 2,199 tests, matrix `29f182ec8959` 20/20 (one
  `reg256` PIT retry); failed `18405dbe2813` and retries are preserved.
- `da7797b3`: duplicate MADT handling, 2,201 tests, matrix `92a69727d62d`
  20/20; the missing-selected-MADT UP/MPS fallback remains open.
- `c8241849`: `_PDC` Intel/Centaur gating and raw capability bits, 2,202 tests,
  matrix `6688012c89c5` 20/20; idle execution, namespace, and feature/Xen gates
  remain open.

Local units `297d7e69` and `f6a58168` are committed.  The latter adds PIC
SCI/GSI registration, PIC resource and legacy-IRQ paths, `_PRT` evaluation,
and dynamic IRQ/MSI allocation.  Final build `c316a2aff578` verified image
`abd8dcaf…`; final3 matrix `661839538a6a` passed 20/20 with QEMU 11.1.4
(eight boots, attempt 1; all raw logs complete).  Evidence is in
`docs/evidence/smp-locking/mps-pic-20261230/final3-matrix/`.  The truncated
final2 capture and successful diagnostic are preserved separately.  Workspace
`workspace-final2-20261230.log.gz` passed 2,228 tests.  The missing-MADT
control remains partial.

Committed unit `a9fd8023` connects valid entries through the real late caller
and handles the no-IO-APIC MPS path.  Build `0423bd060dbc` verified image
`e147c9e1…`; workspace `2c0138d6fc7c` passed 2,232 tests; matrix `f6a86c918480`
passed 20/20 (eight boots, attempt 1).  Both controls shut down; disabled CPU3
hot-add remains open.  Evidence: `docs/evidence/smp-locking/late-mpc-20261230/`.

Open: repeated LAPIC/topology warnings, MPC dump/default/malformed paths,
hot-add/RCU/uevent, MSI/proc verification, and the other SMP gates listed in
the evidence README.  Never substitute a synthetic producer or claim fallback
completion.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/mpparse.c:189-243 rust/arch/x86/kernel/mpparse/src/lib.rs:335-380 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:9758-9850
```

Jobs: docs/engineering/job-delivery.md.
