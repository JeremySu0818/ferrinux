# Valid `nokaslr` GDB diagnostic

Job `c151f55132a9` exited 0. With `nokaslr`, native GDB reported the attach PC
as `acpi_ut_create_caches+71` at `0xffffffff819e1807`, matching the unslid
`System.map` symbol. `Qqemu.PhyMemMode:1` returned `OK`, and a physical read at
`0xf6798` returned the original MPC entry type `0x04`.

This validates the runtime address and physical-memory access. It is not an
unknown-entry dump. The raw output is preserved here. Earlier probes lost the
race by computing the table while the VM continued; the next probe installs the
breakpoint while QEMU is reset-paused.
