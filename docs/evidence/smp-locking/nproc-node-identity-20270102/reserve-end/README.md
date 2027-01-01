# Page-aligned kernel reservation boundary — 2027-01-02

Image: `ff4b94669ff66c3485400344d330f2212ceb075f82d7f06f74c0de06601b7a77`.

The new `ferrinux_kernel_reserve_end` symbol is assigned after `ALIGN(4096)` and
is asserted equal to `ferrinux_brk_start`. The early kernel-image reservation
uses this boundary, while `ferrinux_image_end` remains the actual bss/image end
for other consumers. This mirrors pinned `__end_of_kernel_reserve == __brk_base`.

The fresh GDB dump confirms the predicted merge: one image+brk region at
`0x1000000` with size `0x520000`, flags `0x20`, and node 0. The candidate has
37 reserved regions versus the reference's 39; reserved total is `0x295675d`
versus `0x4e387a6`, and snapshot pages remain `0x7d728` versus `0x7b240`.
The geometry jobs' exit-4 receipts are intentional GDB kills, not boot passes.

Build and image verification pass. Debug and release workspace gates each pass
2,777 tests. The full Q35 matrix retry passes 20/20 with all eight boots on
attempt 1. Fresh NPROC remains DIFF-FAIL at 8028 versus 7881, with matching
`RC`, `BADRC`, and `NULLRC` results. See `nproc/differential.json` and the raw
logs. The earlier truncated flag2048 matrix capture is preserved in
`matrix-failed/`; the focused reproduction and successful retry are in `repro/`
and `matrix-final/`.
