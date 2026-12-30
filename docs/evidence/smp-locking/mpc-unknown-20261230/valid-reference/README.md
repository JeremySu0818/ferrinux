# Valid pinned late-MPC unknown-entry reference

Job `7da9d12fddf8` exited 0 with QEMU exit 99 and a complete orderly-shutdown
log. The reference kernel is
`eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`; the
no-IO-APIC initrd is `be068436283749f6b45b0df6e9d327ff8ef7df934447a14e7501564471d3cc1c`.
The probe uses QEMU 11.1.4, one vCPU, and `nokaslr`.

A hardware breakpoint at `mpparse_get_smp_config` (`0xffffffff835e98e0`) was
installed while QEMU was reset-paused. GDB physical mode was verified, and the
Python step read, modified, wrote, and read back the complete table. The final
MPC entry at offset 200 changed from type 4 to `0xff`; the 208-byte table checksum
is `0xd2`. `table-before.bin` and `table-after.bin` preserve both sides.

`reference.log` lines 89-103 contain `Your mptable is wrong, contact your HW
vendor!`, `type ff`, and 13 full-table rows. Each row starts with two spaces and
`(____ptrval____):`, followed by lowercase hex and ASCII. The log reaches
`FERRINUX-INIT: done, requesting orderly shutdown`. `probe.json` records
`dump_seen: true`, `completion_seen: true`, and the verified injection. QEMU
stderr is empty.

This establishes the dump contract only; the one-vCPU probe is not full topology
or fallback parity. Use the same reset-paused injection for the Rust differential.
Earlier rejected probes are preserved in sibling directories.
