# Nosave allocation follow-up — 2026-12-31

The F.16d-1 nosave path now allocates real 32-byte `nosave_region` nodes through
the live memblock producer and publishes them through an intrusive list. The
previous fixed tuple array and `nosave-cap` sentinel are superseded by the
allocation-failure path; adjacent regions still extend the existing node without
allocating.

Candidate image `09ba408d…` passes workspace job `716de328b4f7` (2,532 tests),
build/verify job `ef9ef577ce91`, and Q35 matrix job `3b8183f43399` (20/20, all
boots on attempt 1, no retries). The live GDB witness confirms both nodes and the
`0x40` reserved-kernel increase. The initial NPROC probe remains DIFF-FAIL:
reference `7881` versus Rust `8029`, because cross-image reservation geometry is
still unresolved.

The allocation-failure branch was induced in Q35 by forcing only the second
non-adjacent allocation's `current_limit` to zero. The post-record ring contains
`register_nosave_region: Failed to allocate 0x0000000000000020 bytes`; GDB shows
the node count, reserved count/total, and list tail unchanged by the failed
allocation. Evidence: `docs/evidence/smp-locking/percpu-first-chunk-20270101/nosave-ring-post/`.
Other early allocation producers, exact NPROC/reservation geometry, VT8237
RESUME_EARLY, and general VFS/SMP gates remain open.

Evidence: [nosave milestone](../../evidence/smp-locking/nosave-alloc-20261231/README.md).
