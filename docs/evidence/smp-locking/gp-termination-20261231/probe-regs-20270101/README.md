# User-#GP register differential after the bounded register dump

The exact set-ID probe was run on candidate image
`9560c02c48843d4dd8d14dfa9a697cfefde10358fea0a7d82c3671bbbe0a717b`
with the same initramfs and Q35 command as the preceding GP probe. Both guest
runners reported `RAN-TO-END (guest orderly shutdown)` and exited 0.

The candidate now emits, after the init panic:

- `RIP: 0033:0x201f02`;
- the same 64 opcode bytes and `<ee>` fault-byte marker as the reference;
- `RSP`/`EFLAGS` from the captured frame;
- the five general-register records from that frame, with no spurious
  `ORIG_RAX` record.

The complete result remains **DIFF-FAIL for full parity**. The candidate SP is
`0x7fffffffee00` versus the reference `0x7fffffffedc0`; RBX and R14 also
differ. The reference auxv also contains `AT_SYSINFO_EHDR` and `AT_RANDOM` and
a 16-byte random area, which the candidate producer does not currently provide;
this is part of the initial-stack geometry gap, not a reason to substitute an
SP constant. The reference CPU, hardware-name, and call-trace records remain
absent from the candidate. Core dumps, CLI/STI fixup, and general VMA
replacement or merging remain open. `differential.json` records the exact
compared lines and remaining differences; the raw logs, metadata, runner
output, and QEMU logs are retained here without normalization.

The formatter regression tests use the pinned reference frame and opcode bytes;
the runtime records above come from the live candidate exception path, not from
those test fixtures.
