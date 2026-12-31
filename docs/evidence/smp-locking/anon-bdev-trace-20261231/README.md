# Anonymous superblock device trace

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
The trace used the pinned `vmlinux` and a disposable Q35 VM with the same
`stat-full.cpio` fixture as the full-stat probes.

## Observed allocation and mount sequence

The symbol-resolved fill trace in `fill/anon-bdev-fill.gdb.log` records:

```
SHMEM dev=1  type=tmpfs
NULLFS dev=2 type=nullfs
SHMEM dev=3  type=rootfs
NULLFS dev=4 type=nullfs
SHMEM dev=9  type=devtmpfs
```

Thus the initramfs `rootfs` superblock receives anonymous device minor 3 in
this boot sequence. This is mount-order state, not a value that the newc parser
may copy or hard-code. The `set_anon_super_fc` assembly stores the allocated
minor at `sb+0x10`; `get_anon_bdev` is inlined into the wrapper in this build.
The fill backtraces are in `fill/anon-bdev-fill.gdb.log`, and the corresponding
job receipts and raw QEMU logs are beside it.

## Consequence for the rewrite

The Rust initramfs model does not currently have the corresponding nullfs,
tmpfs, rootfs, and devtmpfs superblock/mount producers or their anonymous-bdev
allocation order. Assigning `dev=3` in `stat_for` would therefore be a
hard-coded reference value and is not a valid implementation. The `dev`
DIFF-FAIL remains open pending a real superblock/mount and anonymous-bdev
model. Earlier tracing attempts, including missed breakpoints, handshake
failures, and the intentionally interrupted VM, are retained under `attempts/`.
