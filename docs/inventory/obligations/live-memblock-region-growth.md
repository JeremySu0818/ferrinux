# Dynamic memblock region-array growth — next prerequisite

The initcall-blacklist milestone exposed a real valid-input boundary: the
payload's `RegionList` has a fixed 128-entry array and returns
`MemblockError::NoRoom`, whereas pinned Linux grows the array through
`memblock_double_array` (`mm/memblock.c:429-525`). The 64-empty-token probe
failed loudly at this boundary; it must not be hidden by increasing the
constant or synthesizing reservations.

The pinned operation calculates doubled and page-aligned sizes, allocates a
replacement array, copies the old regions and zeroes the new tail, switches
`regions` and `max`, frees a dynamically allocated old array when appropriate,
and reserves the new array when it came from memblock. Failure prints
`memblock: Failed to double ...` and returns `-ENOMEM`; resize is forbidden
before `memblock_can_resize` is established. The new array's allocation can
itself touch the reserved list, so ownership and recursion need explicit
handling.

Rust ownership requires additional care: `MB5C_MEMORY` and `MB5C_RESERVED`
are static `RegionList` owners, and allocation callers hold reborrows into
them. A growth implementation must preserve region identity, flags,
`total_size`, sorted/merged behavior, and allocator reborrows across the
pointer switch. It must also define failure atomicity and what happens to the
pending range and existing entries.

Required next evidence: more than 128 disjoint reservations through the real
allocation caller, growth and growth-failure paths, old/new array ownership,
flag and accounting preservation, and randomized overlap/merge controls. Do
not close the current capacity gate until those producers and callers pass.
