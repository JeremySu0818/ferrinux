# E820 resource array and tree — pinned derivation

Status: design/research only; no implementation or parity claim.

## Producer and current mismatch

The pinned caller is `setup.c:1256`: `e820__reserve_resources()` runs after
`io_apic_init_mappings()` and before `e820__register_nosave_regions()` and
`x86_init.resources.reserve_resources()`. In `arch/x86/kernel/e820.c:1113-1155`
it allocates `sizeof(struct resource) * e820_table->nr_entries` with
`memblock_alloc_or_panic(..., SMP_CACHE_BYTES)`, publishes that array as
`e820_res`, fills one record per live (post-trim) E820 entry, inserts the
non-device records into `iomem_resource`, and only then exposes the separate
pre-trim kexec table through `firmware_map_add_early()`.

The current Rust call at `kernel-x86-64/src/main.rs:38153-38159` implements only
the kexec firmware-map leg. It does not allocate or publish `e820_res`, and it
does not perform the resource insertions. The existing firmware-map entries are
therefore not evidence for this resource-array/tree operation.

## Ownership constraint

The array elements are the live `struct resource` objects: their `parent`,
`sibling`, and `child` links are mutated by resource-tree insertion and are
read again by `e820__reserve_resources_late()` (`e820.c:1178-1197`). Copying
records into the existing fixed-slot `resource::ResourceTree` would leave the
memblock array stale and would not implement the pinned ownership path.
The implementation must either make the tree operate on caller-owned records or
provide an explicit, tested ownership bridge; a copy-back-only solution is not
sufficient because insertion can re-home other records.

The existing `F9_RES_TREE` and `f9_ensure_resource_roots()` own the payload's
`iomem_resource` root. The next change must connect the E820 producer to that
same root, not create an unrelated second tree.

## Semantics to preserve

- Allocate the array for the live table's entry count with the pinned memblock
  alignment and panic-on-failure behavior, including the zero-count domain.
- Compute each inclusive end with the C unsigned arithmetic. Preserve the
  `end != (resource_size_t)end` skip and do not turn invalid ranges into
  firmware-map or allocation successes.
- Use the pinned type mappings: RAM -> `IORESOURCE_SYSTEM_RAM`; other types ->
  `IORESOURCE_MEM`; ACPI/NVS/PMEM/PRAM/RESERVED/SOFT_RESERVED descriptors as in
  `e820.c:1060-1072`.
- A region below 1 MiB is not deferred. At or above 1 MiB, RESERVED,
  SOFT_RESERVED, PRAM, and PMEM are deferred device regions; other types are
  busy and inserted immediately. Preserve the exact busy-flag and insertion
  order.
- `insert_resource()` conflicts are not silently converted into success. The C
  caller ignores its return, so the implementation must retain the resulting
  tree state and expose any diagnostic/event required by the existing model
  rather than inventing a new error or retry.
- Keep the kexec firmware-map source and its allocation/failure behavior
  independent from the live-table resource array.

## Discriminating tests and evidence required

Use a host fixture containing RAM, ACPI, RESERVED, SOFT_RESERVED, a sub-1 MiB
region, a deferred device region, an exact conflict, and a zero-sized/wrapped
entry where the C domain permits it. Observe the allocated array identity,
record fields, parent/sibling/child links, insertion order, and the late
resource walk on both pinned and Rust sides. Include a neighboring control with
no conflicts and an allocation-failure probe for the memblock panic path.

The live x86 caller must be exercised with a reference/Rust differential or an
internal witness that reads the actual array and tree after the producer. Boot
log silence alone cannot close this unit. Preserve the current firmware-map and
NPROC gates independently; do not tune reservation counts or NPROC values to
make this change pass.
