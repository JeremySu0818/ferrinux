# Valid pinned late-MPC dump with four vCPUs

Job `3a91454209ce` exited 0 with QEMU exit 99 and a complete orderly-shutdown
log. The reference kernel is
`eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`; the
no-IO-APIC initrd is `be068436283749f6b45b0df6e9d327ff8ef7df934447a14e7501564471d3cc1c`.
The actual QEMU argument is `-smp 4` with `nokaslr`.

A reset-paused hardware breakpoint at `mpparse_get_smp_config`
(`0xffffffff835e98e0`) preceded execution. GDB physical mode and the complete
208-byte table were verified. The final entry at offset 200 changed from type 4
to `0xff`; the modified checksum is `0xc2`. `table-before.bin` and
`table-after.bin` are preserved and are byte-identical to the Rust probe inputs.

`reference.log` lines 89-103 contain the error, `type ff`, and 13 full-table
rows with the `(____ptrval____)` prefix. It then reports one logical package,
`Allowing 4 present CPUs plus 0 hotplug CPUs`, and reaches orderly shutdown.
`probe.json` has the corrected `smp: 4`; `probe-original.json` preserves the
generator's stale hardcoded field for audit. `dump-compare-smp4.txt` in the
parent directory records `DUMP_SEQUENCE_MATCH True` for both 13-row sequences.
