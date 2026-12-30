# Rust late-MPC dump differential with four vCPUs

Job `6fe544155d76` exited 0 with QEMU exit 99. Image
`f64f3108bffc93d0beb58661587a24f07142895627ac3ca7646e58a2a29145ea`
was injected at `mb5c_memory_accounting` (`0x1043040`) with the same verified
208-byte table as the pinned reference. The actual QEMU argument is `-smp 4`
with `nokaslr`.

The candidate emitted the error, `type ff`, and all 13 hex rows with identical
text and `(____ptrval____)` prefixes. It then reported one logical package and
`Allowing 4 present CPUs plus 0 hotplug CPUs`, and reached
`FERRINUX-INIT: done, requesting orderly shutdown`. `probe.json` records
`dump_seen: true`, `completion_seen: true`, `panic_model: false`, and
`mps_dump_panic: false`; `probe-original.json` preserves the generator's stale
hardcoded `smp` field for audit, while the corrected field is `smp: 4`.

The table before/after images are byte-identical to the pinned reference probe.
`dump-compare-smp4.txt` in the parent directory records
`DUMP_SEQUENCE_MATCH True` for both 13-row sequences. This closes the unknown-
entry dump path only; default/malformed MPC, full warning stack dumps, and the
other SMP gates remain open.
