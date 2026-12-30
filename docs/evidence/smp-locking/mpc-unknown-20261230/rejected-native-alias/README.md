# Rejected unknown-MPC probe: virtual aliases

Job `9065d722d59f` failed with exit 1. `info mem` supplied no regions, and all
 tested low/direct-map aliases failed with `Cannot access memory`. No write or
dump was observed. Raw output and the reference log are preserved here.

QEMU's documented `Qqemu.PhyMemMode:1` maintenance packet provides the required
physical-memory mode; the next probe uses it and verifies the write by
`pmemsave` before continuing.
