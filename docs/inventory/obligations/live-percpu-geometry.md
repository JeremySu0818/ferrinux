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

A partial first-chunk setup producer is implemented in
`rust/mm/percpu/src/chunk.rs` and called by `mb18f3_percpu_setup`: it allocates
the configuration tables, reserved/dynamic chunk objects and maps, and slot
lists through live memblock, publishes their owners, and applies the pinned
incremental hint updates. Initial reference/Rust chunk and per-block metadata
captures match after accounting for the different static extent.

The first dynamic `alloc_percpu` caller is now implemented through
`do_kmem_cache_create`/`s->cpu_sheaves`: the payload allocates and zeros real
first-chunk per-CPU storage, owns it through cache creation and rollback, and
uses charged sheaf addresses through the normal SLUB consumers. The Q35 witness
in `docs/evidence/smp-locking/percpu-dynamic-20270101/live-q35/` shows the first
32-byte area changing allocation bits `36..43` and `free_bytes` from `0x7f70`
to `0x7f50`, followed by a normal `NPROC:done` boot. This is not full f.3b:
the complete `.data..percpu` variable set, new-chunk creation/population, later
dynamic consumers, and exact NPROC/reservation geometry remain open. Final image
`b69b6c97…` passed the full Q35 matrix 20/20 with every boot on attempt 1;
the final before/after witness is in `final2-live/` and the matrix evidence is
in `matrix-final2/`.

The NPROC gate remains **DIFF-FAIL/open**. The latest preserved NPROC captures
have reference `0x7b240` pages/39 regions versus Rust `0x7d733` pages/27 regions;
the reference still has the 176,920-byte section and 53 pages/cpu. Those captures
are historical: the current payload section is 176 bytes with seven templates plus alignment padding and
10 pages/cpu after image `32ab02fe…`, but no fresh NPROC capture has been taken
on that image, so no new NPROC value is inferred. The reference also has later
dynamic per-CPU activity that Rust does not yet consume. Do not hard-code
176,920, copy the reference reservation list, synthesize a dynamic allocation,
or substitute NPROC values. New-chunk/population paths and their exact upstream
diagnostics remain unverified, and the recorded SMP/RCU/IRQ gates remain separate
open work. The separate `__per_cpu_offset` BSS array is published in per-CPU
order; its `__ro_after_init` page protection remains open. Evidence:
`docs/evidence/smp-locking/percpu-first-chunk-20270101/` and
`docs/evidence/smp-locking/percpu-dynamic-20270101/`.

The x86 early-topology follow-up adds the `x86_cpu_to_apicid` and
`x86_cpu_to_acpiid` templates and publishes the early maps into the embedded
units before retiring the early pointers. Image `32ab02fe…` passes debug/release
jobs `fa81e8e0b6dd` and `51dcfd081b08` with 2,664 tests each and Q35 job
`ee8d281775d2` with 20/20 `DIFF-PASS` results and every boot on attempt 1; see
`docs/evidence/smp-locking/percpu-topology-20270101/`. The pre-kick probe verifies
that later native-kick readers use the published per-CPU values rather than the
retired early map. The complete variable set, new-chunk/population paths, exact
NPROC/reservation geometry, and live SMP remain open.

The preemption follow-up adds the 64-bit `__preempt_count` template and real
atomic initcall readers/writers that preserve `PREEMPT_NEED_RESCHED`. Image
`375470b0…` passes debug/release jobs `af9438a769d7` and `b5679f1e9ee2` with
2,664 tests each and Q35 job `8d89ecfe2aa7` with 20/20 `DIFF-PASS` results and
every boot on attempt 1; see `docs/evidence/smp-locking/preempt-count-20270101/`.
Earlier scheduler transitions and exact warning rendering remain open.

The CPU-number follow-up adds the per-CPU `cpu_number` template and setup/AP
read path. Image `7807aea0…` passes debug/release jobs `8923a04338a7` and
`7556c2814450` with 2,664 tests each and Q35 job `83dbf4815c73` with 20/20
`DIFF-PASS` results and every boot on attempt 1; see
`docs/evidence/smp-locking/cpu-number-20270101/`. The invalid-number probe
verifies that AP entry consumes the published value and retains its fail-loud
boundary.
