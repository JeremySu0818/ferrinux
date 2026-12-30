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

The repeated-warning implementation is verified and ready for its local commit.
It adds independent `WARN_ON_ONCE` call-site state and the real missing-MADT
second LAPIC/boot-APIC registration.  Final workspace job `ba4307754bca` passed
2,234 tests; payload image `7044a554…` passed verification; matrix `5690d58c78d0`
passed 20/20 on all eight boots.  The missing control emits one warning at each
site and shuts down; the valid control emits none.  Full C warning stack/register
dumps remain open.  Evidence: `docs/evidence/smp-locking/repeated-warnings-20261230/`.

Open: full warning stack traces, MPC dump/default/malformed paths, hot-add/RCU/
uevent, MSI/proc verification, and the other SMP gates listed in the evidence
README.  Never substitute a synthetic producer or claim fallback completion.

```sh
python3 tools/tests/context.py smp arch/x86/kernel/cpu/topology.c:276-288 rust/arch/x86/kernel/kernel-x86-64/src/main.rs:9515-9585 rust/kernel/printk/tests/warn_once.rs:1-39
```

Jobs: docs/engineering/job-delivery.md.
