# Obsolete RCU-candidate SLUB SMP Miri run — 2026-12-29

Job `5d70c8320fbd` failed with exit `-15` (SIGTERM), ended at
`1798547986.918315`, and its completion notice was delivered. It is **failed
and unverified**, not a passing or complete SLUB SMP Miri run.

The termination was intentional after review found that the candidate's retry
fixture cleared `beenonline`, whereas the pinned offline transition clears
`cpu_started` and leaves `beenonline` set. The run was stopped to avoid spending
the memory budget on an obsolete snapshot. This reason is recorded explicitly;
the signal is not being misreported as a test assertion or OOM failure.

## Raw artifacts and counts

The original runner log is preserved as `runner.log`; all 13 files in the Miri
directory are in `failed-miri-raw.tar.gz`. The runner log contains only
`Waiting for repository Miri slot`. `build.log` shows the RCU rebuild and all 11
test artifacts/run-info entries, ending with `Finished ... in 0.91s`.

Only `sheaf_tests.log` exists among target logs. It contains 51 expected tests
in its list log, six started tests, five completed with `ok`, and the sixth
(`kmem_cache_free_bulk_rejects_invalid_object_before_commit`) in progress at
termination. The other 45 tests were not started. There is no final test-result
line, no `summary.txt`, and no `results.json`; the other ten targets have list
logs but no target logs and did not run. No pass count is claimed for the group.
The raw warnings are the existing integer-to-pointer provenance warnings; no
FAILED, panic, or Miri error marker appears in the partial target log.

## Tested input identity

The job record names base HEAD `6e0c5791b32a6427fc58ed600a0bcc16addddbfb` with
`snapshot: live`; current main HEAD and the pinned reference HEAD remain the
same. Because this was a live run, HEAD alone does not describe the tested
Rust content. The live diff at review is exactly the then-staged old candidate
in `rust/kernel/rcu/src/gp.rs`, `rust/kernel/rcu/tests/boot_concurrency.rs`, and
`rust/kernel/rcu/tests/gp_tests.rs`; there are no unstaged or untracked Rust,
`tools`, or `tests` inputs. The build log's dirty `gp.rs` timestamp
`1798547364.602392116` exactly matches the file's current mtime, and the other
two files predate job launch. `input-identity.txt` records the blob IDs and
hashes. The old candidate patch is preserved as `old-candidate.patch` (originally
`/tmp/opencode/ferrinux-rcu-live-old-candidate.patch`).

## Disposition

The failed job was inspected and its records preserved before ACK. ACK only
clears the finished job record; it does not establish a pass. The full SLUB SMP
Miri gate remains open. The corrected `cpu_started`/`beenonline` model must be
integrated and verified with a fresh run; no AP/RCU offline/online or live
SMP/IRQ/hotplug claim is made here.
