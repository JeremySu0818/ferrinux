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

A partial first-chunk setup producer is now implemented in
`rust/mm/percpu/src/chunk.rs` and called by `mb18f3_percpu_setup`: it allocates
the configuration tables, reserved/dynamic chunk objects and maps, and slot
lists through live memblock, publishes their owners, and applies the pinned
incremental hint updates. Initial reference/Rust chunk and per-block metadata
captures match after accounting for the different static extent. This does not
provide the missing per-CPU section contents or a dynamic allocation caller.

The NPROC gate remains **DIFF-FAIL**. The latest preserved NPROC captures have
reference `0x7b240` pages/39 regions versus Rust `0x7d733` pages/27 regions;
the reference still has the 176,920-byte section and 53 pages/cpu, while the
payload section remains 144 bytes and 10 pages/cpu. The reference also has
later dynamic per-CPU activity that Rust does not yet consume. Do not hard-code
176,920, copy the reference reservation list, synthesize a dynamic allocation,
or substitute NPROC values. General dynamic per-CPU allocation and the recorded
SMP/RCU/IRQ gates remain separate open work. Allocation-failure induction for
the new table/chunk allocations also remains unverified: the fail-loud sentinel
is retained, but exact upstream panic text and failure-state parity are not
claimed. Evidence: `docs/evidence/smp-locking/percpu-first-chunk-20270101/`.
