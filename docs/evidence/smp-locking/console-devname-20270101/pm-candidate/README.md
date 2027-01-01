# PM-aware devname candidate — 2027-01-01

Job `bd7526f35540` exited `0` on live HEAD `fff6ee82…`.  The raw build log,
xtask record, verified image metadata, and exact staged Rust/tools/tests patch
are preserved here.

- Image: `c669dc3fcd7dab5a08c2cf00c86a7e4cfa1847526edf5df201bdbb050bcdda3a`.
- `xtask verify` passed; see `verify.log`.
- Staged patch SHA256: `59f51969807d2d1a918f9f289efe860fd130ca7de2d6b0928ad01e6959d6cef8`.
- No unstaged Rust/tools/tests edits remained at the build launch; all Rust file
  mtimes precede the job start.

The Q35 probe with `console=00:03:0.0 panic=-1` reached orderly shutdown.  Its
raw log contains, in order:

```
Serial: 8250/16550 driver, 4 ports, IRQ sharing enabled
printk: associate the preferred console "00:03:0.0" with "ttyS0"
00:03: ttyS0 I/O:0x3f8 (irq = 4, base_baud = 115200) is a 16550A
printk: console [ttyS0] enabled
```

and ends with `FERRINUX-INIT: done, requesting orderly shutdown`.  The focused
host regression also covers the per-device runtime-PM usage count.  This is a
bounded live witness, not full-console or SMP closure.  The duplicate-entry
option-ordering review finding remains to be corrected before the final gates.
