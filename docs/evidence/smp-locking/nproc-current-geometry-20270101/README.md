# Fresh NPROC reservation geometry (intentional GDB captures)

Two diagnostic jobs intentionally stopped the guests at the NPROC snapshot and
were killed by GDB. They are **failed diagnostic captures, not passing suites**.

- Candidate job `68e64bd07bbe`: exit 4; `RUST_NR_PAGES=0x7d759`, `RCNT=17`,
  `RSV_TOTAL=0x2925fea`.
- Reference job `07955fa50ad0`: exit 4; `REF_NR_PAGES=0x7b240`, `RCNT=39`,
  `RSV_TOTAL=0x4e387a6`.
- Both report `MEM_TOTAL=0x7ff7dc00`.

The candidate and reference dumps differ in the kernel-image extent, per-CPU
storage, and metadata reservations. The ACPI initial-table reservation is
already present; copying the reference kernel extent or inventing regions would
be synthetic geometry and is not an accepted fix. Raw GDB scripts/logs, QEMU
logs, metadata, and job records are retained in this directory and
`reference/`.
