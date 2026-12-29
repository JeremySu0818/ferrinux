# Post-eject `_STA` outcome verification

Job `1e0f413bf3f8` exited 0 after `cargo test --workspace --locked` on the
current staged inputs. The raw log contains 368 result records and 2,172
passing tests, with no failed records and no nonzero ignored counts. All
three changed object IDs match the index; there are no unstaged Rust edits.

Payload `payload-hotplug-sta2-20261230` builds and verifies (image SHA256
`3310228eaf2143af07a14c477397fbf3e9125cdbea1d4dea6fd8fb92fe762a00`). The
normal disposable QMP removal still produces `_OST` 132 then 0 and the
expected offline state. Host regressions cover missing `_STA`, exact
warning status codes, ambiguous-error failure, and normal status outcomes.
A live fault-injected `_STA` failure has not yet been observed; the normal
removal is not evidence for that branch.

SLUB job `e38fa238c084` exited 0 with 395 passing tests in each of the debug
and release profiles, no failed records, and no nonzero ignored counts. Its
raw log and receipt are preserved as `slub-debug-release.log.gz` and
`slub-job.json`.

Tooling job `6685a4eacad2` exited 0 after all 40 repository tooling tests
passed. Its raw log and receipt are preserved as `tooling.log.gz` and
`tooling-job.json`.

The release `acpi-parse` suite also passed 202 tests with no failed or
nonzero-ignored records; its raw log is preserved as
`acpi-parse-release.log.gz`.

Matrix job `61c4b331f3aa` exited 0 with all 20 comparisons passing. Every
boot reached its completion sentinel; `flag4096` used the documented bounded
PIT retry after a `tsc era pit-fail` timeout, and attempt 2 passed. The archive
contains both attempts, all raw logs, metadata, and comparison outputs;
`payload-matrix-job.json` and `payload-matrix.log.gz` preserve the receipt.
