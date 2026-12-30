# Rejected reset probe: QEMU sockets absent

Job `72b2a56832ca` failed with exit 1 before GDB started: the script timed out
waiting for the monitor/GDB sockets. QEMU stderr was discarded, so this is a
harness failure, not an MPC result. The raw job output is preserved here.

The retry must retain QEMU stderr and validate the reset/GDB option combination.
