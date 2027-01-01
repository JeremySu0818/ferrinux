# Dynamic memblock region-array growth — bounded milestone

The fixed-capacity boundary exposed by the 64-empty-token initcall-blacklist
probe is implemented in Rust. `RegionList` retains the pinned 128-entry inline
arrays, while boot-installed growers perform the pinned `memblock_double_array`
operation: page-aligned size calculation, pending-range exclusion for the
reserved array, replacement allocation, full-capacity copy and tail zeroing,
publication, old-reservation release, and new-array reservation. Bounded
add/remove passes fail before mutation and retry after growth with freshly
derived owner borrows.

The implementation and tests are in `rust/mm/memblock/src/{region,alloc}.rs`,
`rust/mm/memblock/tests/growth_tests.rs`, and the x86 boot grower in
`rust/arch/x86/kernel/kernel-x86-64/src/main.rs`. The node-device consumer now
iterates memory regions instead of copying them into another 128-entry array.

Evidence under `docs/evidence/smp-locking/memblock-region-growth-20261231/`:

- image `0e1dc6694e5d815fc9460332a8c8951b791c561d21d91d922dc07b8c77784589`,
  build `d15537b823b1`, verify `4d41622eafbf`;
- workspace `550be4d7ca1c`: 2,540 passed, zero failed/ignored;
- Q35 matrix `c96ae2af549b`: 20/20 DIFF-PASS, no retries;
- internal producer witnesses `80a0c9b8e24d` and `b9fae0b3d86c` (intentional
  kills, not boot passes);
- candidate failure state/log witnesses `041617d7fdf5` and `64d45ca94c91`, and
  reference failure-branch state witness `a9681c9770dc`.

The 64-token reference reports NPROC 7880 while the candidate reports 8029;
that remains **DIFF-FAIL**. Current snapshot probes in
`docs/evidence/smp-locking/nproc-geometry-current-20261231/` show the reference
reserving a larger full-kernel image extent while Rust reserves its actual
smaller loaded image (`ferrinux_image_end == ferrinux_bss_end`). Copying that
extent would be synthetic geometry and is not an accepted fix. The reference
serial failure-log attempt `10c23bc0e3da` is inconclusive and is not a
differential pass.

The later `nproc-node-identity-20270102/final2/` milestone adds bounded
node-aware insertion and the pinned dummy-NUMA/reserved-page relabeling path,
including growth and nonfatal-error regressions. The `reserve-end/` follow-up
adds the page-aligned `__end_of_kernel_reserve` boundary and verifies the
image+brk merge. Neither milestone implements general multi-node SRAT
assignment. Still open: slab-resident replacement arrays,
post-buddy discard, general multi-node NUMA assignment, general reservation
geometry, the reference serial failure diagnostic, and all previously recorded
VFS/SMP gates. Do not close those gates on the basis of either bounded milestone.
