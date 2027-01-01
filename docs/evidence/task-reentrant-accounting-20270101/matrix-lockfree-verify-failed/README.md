# Lock-free verification matrix failed — 2027-01-01

Job `7d2b139a4e7f` exited 1. Its summary is **19/20 DIFF-PASS**, with only
`cmp-reg-4096.txt` failing. This is a failed attempt, not a passing payload
result.

## Raw observations

- `logs/attempts/reg4096.try1.runner` records `VERDICT: TIMEOUT after 180s`.
  The raw `reg4096` log contains SeaBIOS/iPXE and `Booting from ROM..`, then the
  timeout termination; it has no kernel banner, command line, E820 table, or
  completion sentinel. `cmp-reg-4096.txt` consequently reports missing command
  line and E820 data.
- The other seven boots reached the init completion sentinel. `reg2048` again
  has the known 125-line serial-truncation shape: the last kernel record is
  `..TIMER`, followed directly by the three init lines, with no `Run /init` or
  `Memory:` record. Its regular protocol-only comparison still says DIFF-PASS;
  that does not close the raw-capture concern documented in
  `../matrix-lockfree-anomalous-reg2048/`.
- All 20 comparison files were inspected: 19 say DIFF-PASS and the regular
  4096 report says DIFF-FAIL. No retry was permitted for the reg4096 timeout;
  it is not the harness's bounded PIT-calibration flake.

## Same-image control

A focused regular 4096 MiB boot on the identical image and conditions completed
with a full 397-line log and `DIFF-PASS` (`diagnostic-reg4096.log`, `.meta`, and
`diagnostic-reg4096-diff.txt`). This supports an intermittent boot/capture
failure but does not convert the failed matrix into a pass or close the raw
`reg2048` concern.

## Tested inputs

Every matrix metadata file records image SHA-256
`7fd6c9be1c5240b9b3eb78ad4712b32599b4dfedd6e401b4ea515f339b749736`, matching
the current image and `payload-build-record-lockfree.json`. The current index
still has the same 11 Rust blob IDs recorded in `tested-inputs.json`, with no
unstaged Rust changes. The job used the live snapshot at HEAD
`cd48cc4d2e4afeb06a38b47ddb8ba4d0a0d0aa4d` and the pinned Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The failed matrix, raw attempt logs, all comparison reports, job receipt, and
input manifest are preserved here. The earlier anomalous job and its successful
same-image diagnostic remain separately preserved. No acknowledgement of this
failed job is being treated as evidence of payload acceptance.
