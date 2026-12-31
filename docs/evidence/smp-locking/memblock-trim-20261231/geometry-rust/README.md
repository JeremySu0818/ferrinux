# Post-fix Rust memblock geometry diagnostic

Image: `53da317a4236723dbed1a45629c32eab5a7440afbd56cd9dda86ee621c84c792`.
The snapshot breakpoint is the NPROC memblock store at `0x10690d8` in the
release payload ELF. The GDB script and raw output are in this directory.

The first diagnostic (`attempts/geometry-rust-1/`) was intentionally killed by
GDB and has no completion marker; its job exit `4` is not a boot pass. A second
identical diagnostic captured the GDB output in `gdb.log` and was also
intentionally killed. Both receipts and serial logs are preserved.

The dump shows:

- memory region 0 is `[0x1000, 0x9f000)` (`size=0x9e000`), matching the
  pinned partial-page trim;
- `MEM_TOTAL_FIELD=0x7ff7dc00` while the current region sum is
  `0x7ff7d000`, matching the reference's incremental `total_size` behavior;
- `RUST_NR_PAGES=0x7d779` at the snapshot.

The remaining NPROC difference is cross-image reservation geometry, including
the kernel-image and metadata extents. It is not hidden or corrected with a
hard-coded value. These are intentional-kill diagnostics, not successful boot
or differential gates.
