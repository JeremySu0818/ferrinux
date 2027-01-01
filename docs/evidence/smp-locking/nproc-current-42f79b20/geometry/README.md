# Reservation geometry differential — committed standard-I/O image

The candidate and reference were booted with the same preserved probe archive,
Q35, `qemu64`, 2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.
The GDB captures intentionally killed the guests after the snapshot; their
failed harness receipts are diagnostics, not passing boot suites.

## Like-for-like observations

- Memory regions are identical: two regions with the same base, size, flags,
  and node identity. Both `total_size` fields are `0x7ff7dc00`; both computed
  region sums are `0x7ff7d000` (the pinned trim accounting is preserved).
- Candidate snapshot pages are `0x7d728` versus reference `0x7b240`
  (delta `0x24e8`). The matched probe reports candidate `CUR=MAX=8028` versus
  reference `CUR=MAX=7881`, while `RC=0`, `BADRC=-22`, and `NULLRC=-14` match.
- Candidate reserved count is 37 versus reference 39. Reserved total is
  `0x295669d` versus `0x4e387a6` (delta `-0x24e2109`); reserved-kernel sum is
  `0x2855241` versus `0x4d3d34a` (delta `-0x24e8109`).
- The kernel-image reservation at `0x1000000` is `0x50ef40` in the candidate
  versus `0x2952000` in the reference (delta `-0x24430c0`). The candidate also
  has a separate `0x150f000`/`0x11000` extent.
- Each of the three captured per-CPU extents is `0xa000` in the candidate
  versus `0x35000` in the reference (delta `-0x2b000` each).

The complete region inventories and computed fields are in
`../geometry-differential.json` and `../geometry-differential.txt`; raw GDB
output and scripts are in `../geometry-rust-full/` and `../geometry-reference/`.
No NPROC value, reservation, or reference geometry was synthesized or tuned.
The next action is to trace the missing or differently sized reservation
producers through their actual callers and configuration, then implement and
verify the responsible operation rather than overriding the observed value.
