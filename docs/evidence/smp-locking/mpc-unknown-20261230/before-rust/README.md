# Failing Rust base: late MPC unknown-entry dump

Job `416f68d462b8` exited 0 as a probe harness, but the candidate did **not**
pass. Image `7044a55426d48da6dadcfedbb83fde0af67eee7a1882162838e02b3738615f92`
was injected at `mb5c_memory_accounting` (`0x1043470`) with the same verified
208-byte modified table as the pinned reference. The candidate emitted
`Your mptable is wrong, contact your HW vendor!` and `type ff`, then stopped at
`FERRINUX-PANIC-MODEL: f16 mps-dump out of model 0xc8` (reference.log lines
89-91). It emitted no hex rows and did not reach orderly shutdown;
`completion_seen` is false and `mps_dump_panic` is true.

The raw job output, candidate log, probe result, injection result, table images,
and QEMU stderr are preserved here. This is the failing-base trace for the dump
implementation, not a passing result.
