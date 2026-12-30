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

The late-MPC dump implementation is verified and ready for its local commit.
Workspace `f24adde8b1b9` passed 2,236 tests; image `f64f3108…` passed verification;
matrix `8ae9866bc59f` passed 20/20.  The four-vCPU unknown-entry dump matches all
13 rows and shuts down.  Evidence: `docs/evidence/smp-locking/mpc-unknown-20261230/`.

Open: full warning stack traces, MPC default/malformed paths, hot-add/RCU/uevent,
MSI/proc verification, and the other SMP gates listed in the evidence README.
Never substitute a synthetic producer or claim fallback completion.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/mpparse.c:181-243 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:9791-9870 rust/arch/x86/kernel/mpparse/tests/hexdump.rs:1-35
```

Jobs: docs/engineering/job-delivery.md.
