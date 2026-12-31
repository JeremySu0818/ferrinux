# Live command-line buffer witness

Candidate image: `c03658318be53ceb96d65a2b1088b43d971ddb5564168b8fa7f2db65bb7e7398`.
The intentional GDB diagnostic stopped at the NPROC snapshot store (`0x10697e8`)
and is not a boot pass. Its raw output is `gdb.log`; the script, job receipt,
and serial log are preserved alongside it.

The dump shows `ready=1` and two distinct allocations, each 31 bytes:

- saved buffer `0x7ffd6240`;
- static buffer `0x7ffd6200`.

Both contain `console=ttyS0 panic=-1 nokaslr` followed by a NUL. The saved
allocation has its own `0x1f` reserved region; the static allocation is covered
by an adjacent compatible reserved region, as expected from memblock merging.
The reserved-kernel total is `0x2805b8e`, compared with `0x2804b50` on the prior
nosave candidate (`0x103e` total delta, including image-layout and other
reservation changes as well as these buffers).

The NPROC snapshot is `0x7d778` pages, one page below the prior candidate's
`0x7d779`, while the resulting `CUR=MAX=8029` limit is unchanged by the pinned
integer formula. The initial reference/Rust NPROC values remain `7881` versus
`8029`; exact reservation geometry is still open.
