# Rejected unknown-MPC probe: native GDB low-address access

Job `44e9d18cf035` failed with exit 1. Native GDB connected to the early Linux
kernel, but `x/1bx 0xf6710` returned `Cannot access memory`; no write or dump
was observed. Raw output and the reference log are preserved here.

The next diagnostic queries `info mem` and tests direct-map aliases. A physical
address is not assumed to be directly readable by GDB at this boot stage.
