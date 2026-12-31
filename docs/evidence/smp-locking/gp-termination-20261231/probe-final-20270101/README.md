# Final exact set-ID user-#GP differential

Job `b1e1de5fe3fd` passed with exit 0 on final image
`c2cf1deb5f3e89ab51db64a840c71b6707a8b1490fe3f1f0947c6e98d0bd1dcd`.
Both guest runners reported `RAN-TO-END (guest orderly shutdown)`.

The candidate emits the pinned `traps: ` prefix, the same instruction pointer,
error code, file/VMA suffix, init panic text and exit code as the reference.
The complete result remains **DIFF-FAIL for full parity**: the candidate fault
SP is `0x7fffffffee00` versus the reference `0x7fffffffedc0`, and the reference
CPU/call-trace/register-dump records are absent from the candidate. Core-dump
generation, CLI/STI fixup, and general VMA replacement/merging remain open.

`differential.json` records the exact lines and remaining gaps. Raw logs,
metadata, runner output, and the job record are retained in this directory.
