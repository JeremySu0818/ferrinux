# Per-CPU geometry and NPROC reservation producers

Status: open; the active `smp` obligation remains **recheck**.

The preserved geometry witnesses show a real cross-image producer difference,
not a value to tune. At the NPROC snapshot, the reference has 39 reserved
regions and Rust has 13 in the earlier capture; the fresh `9560c02c…` capture in
`docs/evidence/smp-locking/nproc-current-geometry-20270101/` has 17 Rust regions
and 39 reference regions. The reference's per-CPU extents are `0x35000` bytes
(53 pages), while the Rust payload has `0xa000` bytes (10 pages). The reference
also reserves a larger full-kernel image extent and additional metadata regions.
See `docs/evidence/smp-locking/nproc-order-final-20261231/geometry-reference/`
and `geometry-rust/`.

The production sizing path is `mb18f3_percpu_setup` in
`rust/arch/x86/kernel/kernel-x86-64/src/main.rs`: it derives `static_size` from
the payload's own `__per_cpu_start`/`__per_cpu_end` section. The current
`1732264b…` symbols are `0x1288000` and `0x1288090` (144 bytes); nearby comments still say 80 bytes,
a documentation conflict to correct in the per-CPU unit. The reference's
corresponding section is 176,920 bytes. The `percpu` crate's `build_alloc_info`
tests already derive the reference's 53-page result when supplied that extent;
they do not justify substituting it into the smaller payload.

The next implementation must provide the missing real per-CPU section contents
and allocator/reservation producers, with their ownership and failure paths,
before changing the NPROC estimate or reservation geometry. Do not hard-code
176,920, copy the reference reservation list, or substitute NPROC values.
General dynamic per-CPU allocation and the recorded SMP/RCU/IRQ gates remain
separate open work.
