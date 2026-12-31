# Init-option differential matrix

All candidate runs use the immutable image recorded in `build/image.sha256`.
Reference and candidate use the same archive, append line, QEMU, and marker.

1. `initramfs.cpio.gz` (valid `/init` and `/altinit`), append
   `console=ttyS0 panic=-1 init=/altinit`: both must run `/init`; this is the
   ramdisk-priority control.
2. The same archive with `rdinit=/altinit`: both must run `/altinit`.
3. `initramfs-priority.cpio.gz` (non-executable `/init`, valid `/altinit`),
   append `init=/altinit`: both must report `Failed to execute /init (error
   -13)` and then run `/altinit` successfully.
4. The priority archive with `rdinit=/altinit`: both must run `/altinit`
   directly.
5. `initramfs-full.cpio.gz` with `rdinit=/missing`: both must emit
   `check access for rdinit=/missing failed: -2, ignoring` and the bounded
   root-access panic.
6. The priority archive with `init=/missing`: both must report the `/init`
   exec error, then `Run /missing as init process` and `Requested init
   `Kernel panic - not syncing: Requested init /missing failed (error -2).`
   The expected panic-runner failure is retained separately from successful
   boots.

The normalized observations are compared with `compare_init_options.py`.
Timestamps, debug argument/environment dumps, and full call traces are outside
this bounded comparison. General VFS path resolution, non-regular files,
init argument arrays, full root mounting, dynamic RegionList growth, NPROC
geometry, and the other recorded SMP gates remain open.
