# Producer ordering review

The first payload candidate called `f_reserve_standard_io_resources` directly
after `f_e820_firmware_map_early` and before `f16d1_nosave_and_pci_gap`.
That was wrong: pinned `setup_arch` calls `e820__register_nosave_regions` at
`setup.c:1257` before `x86_init.resources.reserve_resources` at `:1259`, and
only then calls `e820__setup_pci_gap` at `:1261`.

The corrected candidate moves the producer into `f16d1_nosave_and_pci_gap`
between its existing `f16d1_register_nosave_regions` and `f16d1_setup_pci_gap`
calls. The combined helper's endstate gate remains after both operations.
Build `0d4c1ee4eb23` and its focused boot are the candidate for further
verification; initial build `1c4f5689e08c` and its stalled boot are retained
only as diagnostics, not as passing evidence.
