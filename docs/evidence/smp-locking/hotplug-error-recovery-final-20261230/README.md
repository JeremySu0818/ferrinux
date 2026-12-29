# Workspace verification: hotplug error recovery

Job `432bee163480` exited 0 after `cargo test --workspace --locked` on the
current staged Rust inputs. The raw log contains 368 result records and
2,171 passing tests, with no failed records and no nonzero ignored counts.
All 18 staged object IDs in the log match the index at review time; there
are no unstaged Rust edits.

The payload for the same source snapshot was built and verified as
`payload-hotplug-final2-20261230` (image SHA256
`0f3dd4f01558a7a4417e5ea90cde5e17efa2a1b028ee1a1b0d1f434003c5ca19`).
The disposable QMP removal probe produced `_OST` 132 then 0, removed CPU1,
and observed online mask 0xd, RCU counts 4/3, SLUB/CPUHP offline state,
task CPU mapping, and an empty notification queue.

Matrix job `ae1dd2e4ae3b` also exited 0: all 20 comparisons are DIFF-PASS,
every boot reached its completion sentinel on the first attempt, and the
metadata identifies the same image hash. `matrix-logs.tar.gz` preserves the
attempt runners, raw boot logs, metadata, and comparison outputs;
`payload-matrix-job.json` and `payload-matrix.log.gz` preserve the receipt
and launcher output. The 0x103 runtime path, `_STA` evaluation-failure status
mapping, IOAPIC misroute statistic, live RCU callback migration,
insertion/online transitions, real scheduler/IRQ interleaving, `maxcpus>4`,
and W+X parity remain open; this is not complete CPU-hotplug acceptance.

Final profile/tooling jobs `146322643f24` and `394394d82d9b` exited 0:
SLUB debug passed 395 tests and SLUB release passed 395 tests, with no
failed or nonzero-ignored records; all 40 repository tooling tests passed.
Their raw logs and receipts are preserved as `slub-debug-release.log.gz`,
`slub-job.json`, `tooling.log.gz`, and `tooling-job.json`.
