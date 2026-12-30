# GDB transport smoke check

Job `d672af163fc4` exited 0. Using `target remote /tmp/opencode/gdb-smoke2/gdb.sock`,
the native GDB client read `0xffff0 = 0xea` and `0 = 0`, reported `rip = 0xfff0`,
and detached cleanly. This validates the QEMU/GDB transport only; it is not an
MPC differential oracle. The raw job output is preserved here.
