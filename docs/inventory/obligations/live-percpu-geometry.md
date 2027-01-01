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
the payload's own `__per_cpu_start`/`__per_cpu_end` section. For candidate
`d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`, the symbols
are `0x12b9000` and `0x12b90b0` (176 bytes), with seven templates; older 80/144-byte
comments are stale and must not drive geometry. The reference section is 176,920
bytes with 310 symbols. The raw inventories are in
`docs/evidence/smp-locking/percpu-ro-after-init-20270101/build/`.
The `percpu` crate's `build_alloc_info` tests derive the reference's 53-page
result only when supplied that extent; they do not justify substituting it into
the smaller payload or copying/padding the reference variable set.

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
are historical: the earlier payload section was 176 bytes with seven templates plus alignment padding and
10 pages/cpu after image `32ab02fe…`; the current calibration follow-up below supersedes that count. The reference also has later
dynamic per-CPU activity that Rust does not yet consume. Do not hard-code
176,920, copy the reference reservation list, synthesize a dynamic allocation,
or substitute NPROC values. New-chunk/population paths and their exact upstream
diagnostics remain unverified, and the recorded SMP/RCU/IRQ gates remain separate
open work. The separate `__per_cpu_offset` array is now published in per-CPU
order in `.data..ro_after_init`; candidate `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`
has a measured RW=0 array-page PTE after `mark_readonly`. This bounded layout
and protection observation is in
`docs/evidence/smp-locking/percpu-ro-after-init-20270101/`; it does not close
the full variable set, new-chunk/population, NPROC, or live SMP gates. Earlier
first-chunk evidence remains in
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

## Next caller-driven inventory (not an implementation claim)

The corrected symbol inventory identifies real work rather than a byte-count
target. `current_task` now has a bounded per-CPU pointer/read path and explicit
idle/init publication, but its scheduler migration/RCU owner and independent
live CPU callers remain open. `irq_stack_backing_store`, `cpu_tss_rw`,
`exception_stacks`, and `entry_stack_storage` need actual per-CPU stack/TSS
producers and live IRQ/AP entry callers; the earlier GDT/IOPERM correction does
not populate them.
`deferred_percpu_work` and `slub_flush` are currently modeled in `SlubState`
parallel arrays, not in the payload's per-CPU section; migrating them requires
dynamic per-CPU ownership and real SMP/flush callers. `this_cpu_off` remains a
separate abandoned candidate because no live `raw_cpu_ptr` caller justifies it.
The next increment must select one such caller and implement its storage,
allocation, initialization, and failure behavior through that caller, with a
reference/Rust differential. Copying or padding the reference section is not an
acceptable substitute.

The [attachment review](../../evidence/smp-locking/percpu-attachment-review-20270101/README.md)
observed the first allocation at bits 44 through 51 on image 9e6d6062.
The updated typed storage checks precede publication and retry an interrupted
release before allocating another descriptor. The four-CPU host and guest
checks leave the wider geometry and lifecycle gates open.

## Bounded current_task increment

The final candidate `25484606c9a34b346c83a5f415bc9011de9c5c8adf9d67bdb083ae01a0c73e8c`
adds the per-CPU pointer and read-only task backend with explicit x86 idle/init
publication. Debug and release workspaces each pass 2708 tests; Q35 job
`f911d3836df0` passes 20/20, and the matched signal-mask probe matches 39/41
fields with only the two known `kill`-producer differences. Evidence:
`docs/evidence/current-task-percpu-20270101/`.

This does not close scheduler context switches, migration, real SMP/RCU
interleaving, independent live CPU callers, the complete per-CPU variable set,
or NPROC geometry. `set_current_on_cpu` remains metadata rather than a full
context-switch implementation.

## Early firmware-map increment

The `4e34b2d9e60da709fddad2b4463bd6de462bb99c75417db31c76ad1e1f6d2ff5`
candidate preserves the pre-trim kexec E820 table and allocates/initializes nine
104-byte `firmware_map_entry` objects through memblock. It also takes the HPET
fired-counter and T1 CFG values in one IRQ-excluded endstate snapshot, avoiding
an IRQ8-between-reads mismatch. Debug and release workspaces each pass 2716
tests; Q35 job `a4c3a396798b` passes 20/20 with full raw boots, and four focused
512 MiB flag boots pass without an HPET panic. The matched NPROC probe on this
image remains DIFF-FAIL (reference 7881, candidate 8028) with matching `RC`,
`BADRC`, and `NULLRC`. Evidence: `docs/evidence/task-reentrant-accounting-20270101/`
and `docs/evidence/task-reentrant-accounting-20270101/nproc-hpet/`.

The separate E820 resource array/tree transition, full `WARN_ON` stack rendering,
complete per-CPU variable set, scheduler context switches, and NPROC geometry
remain open. The unchanged NPROC value is not a parity claim.

## Node-identity follow-up (2027-01-02)

The reserve-end candidate `ff4b9466…` implements node-aware memblock insertion,
the pinned reserved-page relabeling pass, and the page-aligned kernel reservation
boundary. Image and used-brk reservations merge to `0x520000`; fresh geometry
has node 0 on in-DRAM regions and `NUMA_NO_NODE` only on the two outside-DRAM
regions, with 37 reserved regions versus the reference's 39. NPROC remains
8028 versus 7881, and the matrix retry passes 20/20. The kernel-image, per-CPU,
and metadata producer differences remain open. Evidence:
`docs/evidence/smp-locking/nproc-node-identity-20270102/reserve-end/`.

## Calibration-state follow-up (2027-01-02)

Image `269e7bb0b8bc532273a1521ee60f6245dd7d62754226036f19e506a34517f955`
has a `0x230`-byte `.data..percpu` section with ten templates plus alignment
padding. The new `CpuInfo` and `cpu_loops_per_jiffy` objects are real embedded
producers, not padding to imitate the reference's 176,920-byte section. The
fresh early capture has 37 reserved regions versus the reference's 39 and
`RUST_NR_PAGES=0x7d727`; NPROC remains 8028 versus 7881 DIFF-FAIL. AP3 probes
show `cpu_loops=0` with nonzero initial `cpu_info` before calibration and both
objects populated at park. The complete per-CPU variable set, new-chunk and
population paths, and exact reservation geometry remain open. The initial
direct-map producer has since landed; see the direct-map producer evidence.
Evidence: `docs/evidence/smp-locking/nproc-node-identity-20270102/cpu-info/`.

## Producer audit (2027-01-02)

The reference raw stack identifies the first `0x7fc00000`/`0x200000`
reservation as `init_mem_mapping` → `kernel_physical_mapping_init`. Rust now
has a live initial direct-map producer with matched PGD/PUD/PMD chain evidence;
its image-specific reservation geometry still differs and is not tuned. The
`0x7ffdb680`/`0x3980` reservation is `alloc_node_data(0)` under `numa_init`, and
the Rust producer already allocates that extent at the same address. The later
`0x7fc00000` allocation is in `vmemmap_populate_hugepages`, not the per-CPU
embed path. Hash and other metadata producers have live Rust callers; their
exact cross-image geometry remains open. Do not infer a missing per-CPU or
page-table reservation from an address alone. Evidence:
`docs/evidence/smp-locking/nproc-node-identity-20270102/reference-pgt/` and
`docs/evidence/smp-locking/nproc-node-identity-20270102/direct-map-producer-20270102/`.
