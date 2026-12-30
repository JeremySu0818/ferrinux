# Rejected unknown-MPC probe: single-CPU GDB reads

Job `6f74c27f1b1c` failed with exit 1. Even with one BSP, every GDB `m` read
returned `E14` and the memory-map response was empty. No write or dump was
observed. Raw output and the reference log are preserved here.

The failure is not evidence about the MPC path. A different, verified memory
injection mechanism is required.
