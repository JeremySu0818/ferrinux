# NPROC geometry follow-up on the committed current-task image

The matched probe on image `25484606c9a34b346c83a5f415bc9011de9c5c8adf9d67bdb083ae01a0c73e8c`
and the pinned reference reports reference `RC=0 CUR=MAX=7881 BADRC=-22 NULLRC=-14`
and candidate `RC=0 CUR=MAX=8028 BADRC=-22 NULLRC=-14`. This remains
**DIFF-FAIL for initial NPROC geometry**, not a mutation-logic result. Raw probe
logs and metadata are in `probe-reference-qemu/` and `probe-candidate-qemu/`;
the field comparison is `probe-differential.txt`.

Two intentional GDB diagnostic jobs (`5772f96f869f` and `a305f5f9adca`) exited
4 because their scripts killed the stopped guests at the pinned NPROC snapshot.
They are failed diagnostic captures, not passing suites and do not have the
`NPROC:done` completion marker. Their raw job logs, QEMU logs, GDB scripts, and
region dumps are retained here.

The candidate snapshot reports `RUST_NR_PAGES=0x7d735`, `RCNT=27`, and
`RSV_TOTAL=0x2949f0a`; the reference reports `REF_NR_PAGES=0x7b240`, `RCNT=39`,
and `RSV_TOTAL=0x4e387a6`. `regions-comparison.txt` records the normalized
region comparison. The reference has additional small reservations and larger
per-CPU/metadata extents; no reference region list or NPROC value is synthesized
in production.

Wrapper-level traces and the static allocator call-site map identify the actual
producers: nine `0x68` allocations from `firmware_map_add_early`, the `0x280`
resource array from `e820__reserve_resources`, HPET/IO-APIC allocations, and
per-CPU metadata. `wrapper-callers.txt` and `memblock-callsites.txt` preserve
the mapping. The next bounded unit is the kexec-table/firmware-entry producer;
the resource array/tree transition and full SMP/NPROC geometry remain open.
