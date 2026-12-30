# Rejected unknown-MPC probe: GDB memory map/address selection

Job `2f87dece0888` failed with exit 1. The four-CPU probe returned `E14` for
all tested GDB reads and an empty `qXfer:memory-map` response. No write was
attempted and no unknown-entry dump was observed. Raw output and the reference
log are preserved here.

The next diagnostic uses a single-BSP VM to eliminate GDB thread-selection
ambiguity; it remains only a probe until a read/write and `pmemsave` verify the
injected byte.
