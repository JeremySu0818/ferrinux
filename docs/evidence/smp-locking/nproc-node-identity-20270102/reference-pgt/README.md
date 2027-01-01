# Reference reservation and page-table diagnostics

These are intentional-kill diagnostics, not boot passes. The matched boot inputs
are the pinned reference bzImage
`eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d` and
probe initramfs `d4afddfef09b712dee1de5b8502c847d850609326bb13ae94facf4c1bedb5e61`.
See `low-bt2/input-identity.json` for the symbol-analysis inputs and hashes.

## Low reservation producer

`trace2/gdb.log` records `RESERVE base=0x98000 size=0x7000` immediately after
the brk reservation and before the real-mode `0..1 MiB` blanket. The raw stack
in `low-bt2/gdb.log` resolves the optimized caller chain as:

`__memblock_reserve` -> `memblock_alloc_range_nid` ->
`memblock_phys_alloc_range` -> `reserve_real_mode` -> `setup_arch` ->
`start_kernel`.

The decisive return addresses are `0xffffffff8360b9f7` in
`memblock_phys_alloc_range` and `0xffffffff835d831d` in `reserve_real_mode`.
Thus this is the real-mode trampoline allocation, not an `alloc_low_pages` or
initial-page-table reservation.

The pinned symbols give `real_mode_blob_end - real_mode_blob = 0x6264`, so
`real_mode_size_needed()` returns `PAGE_ALIGN(0x6264) = 0x7000`. The candidate
release symbols give `f21_trampoline_end - f21_trampoline_start = 0x154`, so
the corresponding size for the Rust blob is one page. The existing candidate
reservation at `0x9e000`/one page is therefore consistent with its own blob;
forcing the reference `0x98000`/`0x7000` geometry would be synthetic tuning.
The remaining candidate/reference geometry differences stay open and are not
claimed to be explained by this one producer.

## Page-table probe

`inspect2/gdb.log` and `inspect3/gdb.log` read the reference direct map through
`page_offset_base`. They confirm real 4 KiB PTE allocation (`CR3=0x2e30000`,
`PGD[273]=0x3942067`, `PUD[0]=0x3943067`, `PMD[0]=0x3944067`). They do not
establish a missing Rust `init_memory_mapping` caller; no synthetic page-table
reservation is inferred from these captures.

The failed first probe (`failed-gdb.log`) attempted to read physical CR3
addresses directly and is retained as a diagnostic. Job `4ea1aed86858` was an
intentional GDB kill and has been acknowledged only as such.

## High reservation callers

`high-callers/gdb.log` resolves two distinct producers rather than labeling all
high reservations as per-CPU state:

- The first `0x7fc00000`/2 MiB reservation has a raw return address in
  `init_mem_mapping`, confirming that the pinned reference really allocates
  initial direct-map page-table storage. Rust still has no corresponding early
  caller; this remains an open producer gap, not a reservation to synthesize.
- The `0x7ffdb680`/`0x3980` reservation is reached through `alloc_node_data` and
  `numa_init`, so it belongs to NUMA node-data setup, not the per-CPU embed
  allocator. The later `0x7fc00000` reservation is in the vmemmap population
  path. These paths need separate caller audits.

Job `ace987ea0d13` was another intentional GDB kill. Its raw boot log, metadata,
GDB trace, job receipt, and input hashes are preserved under `high-callers/`;
it is not a boot or differential pass.
