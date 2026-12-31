# Fresh reference geometry capture

Job `07955fa50ad0` failed with exit 4 because the diagnostic GDB script killed
the guest at the pinned snapshot. The raw log has no `NPROC:done` or init
completion marker and ends with `Terminated via GDBstub`; this is intentional,
not a boot-pass claim.

The capture reports `REF_NR_PAGES=0x7b240`, `RCNT=39`, and
`RSV_TOTAL=0x4e387a6` with `MEM_TOTAL=0x7ff7dc00`. The script, raw region dump,
QEMU log/metadata, and job record are retained here for comparison with the
candidate capture in the parent directory.
