# Rejected unknown-MPC probe: `pmemload` unsupported

Job `f03efd2510a7` exited 0, but this is not a valid differential oracle.
QEMU 11.1.4 answered `unknown command: 'pmemload'`; the script therefore did
not install the modified BIOS bytes. `probe.json` records `dump_seen: false`,
and `reference.log` shows the original IO-APIC[0] registration and orderly
shutdown rather than an unknown-entry dump.

The raw job output, reference log, probe result, and original/modified memory
images are preserved here. The modified image is only a proposed input and was
never applied by QEMU. A supported injection method is required before this
probe can be used for implementation verification.
