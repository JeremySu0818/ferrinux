# Rejected unknown-MPC probe: GDB address error

Job `1a6a62244d86` failed with exit 1. QEMU's GDB stub returned `E14` for the
initial `m` read at `0xf6710`; the script stopped before any write or
`pmemsave`. The raw job output and reference log are preserved here. No
injection or unknown-entry dump was observed, so this is not an oracle.

The next probe must query the guest memory map and verify both the selected
address and the write before continuing the VM.
