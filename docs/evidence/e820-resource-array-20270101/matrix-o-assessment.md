# Failed matrix 0a97912a47bd assessment

- Job exit status: 1; matrix result: 19/20 checks passed.
- Tested image: `cc1d99fce4a59c520338e8e18bf2361db61e9f5455990e1742d32d8d5b62f8db`, matching `build-record-diagnostic-o.json` and every matrix `.meta` file.
- `matrix-o/` preserves all 20 comparisons, all eight raw logs and metadata, `attempts.txt`, and every attempt runner/log. `job-0a97912a47bd.log` preserves the launcher result.

## Failures and evidence limits

1. `reg256` timed out before the Linux banner. Its raw log contains only SeaBIOS/iPXE and `Booting from ROM..`; `cmp-reg-256.txt` is DIFF-FAIL because there is no command line, E820 table, or gap sequence. `attempts.txt` records `no-completion-sentinel` and the runner records a 180-second timeout.
2. `reg2048` has a 124-line raw log that jumps from timer setup directly to the init completion sentinel, with no PCI or later boot messages. `cmp-reg-2048.txt` is only a protocol-subset DIFF-PASS; the sentinel does not make this truncated capture a complete boot. The original QEMU log and matrix copy have the same SHA-256 (`180b14e4b921de3efc2277e8c4f3c6363ec1d95beb81d61edd36644e17d9fbaf`).
3. The other 18 comparisons are DIFF-PASS. All other attempt runners report `RAN-TO-END (isa-debug-exit)`; no additional comparison failure was found.

## Independent reproductions

- `repro-reg256.log` and `repro-reg2048.log` are fresh runs of the same image and runner arguments. Both produced complete 390-line boots with Linux, PCI, and init completion messages and `RAN-TO-END` receipts.
- The failed matrix was run while Clippy and disposable scratch builds were active. Host contention is a possible explanation for the two abnormal captures, but this is not proven and is not used to dismiss them. The failed matrix is preserved for review and is not a passing gate; a fresh quiet matrix is required after the source review fixes.

NPROC remains a separate pre-existing DIFF-FAIL and is not changed by this assessment.
