# Original set-ID GP reproduction

Job `6f558ee4b16b` failed with exit 1 because the existing probe runner
requires both runner processes to return zero. This is a deliberately retained
**failed reproduction**, not a passing gate. The reference returned zero after
its guest panic/shutdown; the candidate returned 3 after the 60-second timeout.

The raw reference and candidate boots, metadata, runner logs, job record, and
input hashes are preserved here. Both used
`auxv-probe-setuid-norandmaps.cpio.gz` and the same Q35 arguments. The reference
image is `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`;
the candidate image is `b21f397e95a53c8453a2ef29412cf1f1b3cfe184ffad18d7dad58ed66656c649`.

The reference reaches `traps: init[1] general protection fault`, then
`Kernel panic - not syncing: Attempted to kill init! exitcode=0x0000000b`.
The candidate reaches `AUX_NULL` and then times out without either record.
This reproduces the open user-#GP/signal/init-termination obligation; it does
not establish parity or close any other gate.
