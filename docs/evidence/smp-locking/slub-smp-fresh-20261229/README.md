# Fresh full SLUB SMP Miri group — 2026-12-29

Base implementation: `6e0c5791b32a6427fc58ed600a0bcc16addddbfb`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Status: **failed and unverified**. The runner exited `1`; `sheaf_tests`
was killed with return code `-9` after 22,564.366 seconds. Ten other targets
completed 98 tests, but the full expected set is 149 tests. This is not a
full-group pass, SMP closure, or live scheduler/IRQ/hotplug result.

Job `635d62f1f0a8` used a live snapshot at the base implementation above and
default Miri flags (`miriflags: null`). Its exact command and raw job record
are in `commands.txt` and `failed-job.json`. The original runner output is
preserved as `runner.log`; all 25 files in the Miri result directory are in
`failed-miri-raw.tar.gz`.

## Target review

- `sheaf_tests`: expected 51, observed 40, return code `-9`; 40 raw tests
  reached `ok`, the next test (`shared_try_return_conflict_preserves_pair_and_restores_lock`)
  started without a result, and 10 tests were not started. Eleven expected
  names are absent from `observed_tests`; there is no final test-result line.
  The runner's `passed=0 failed=0 ignored=0` describes the incomplete target,
  not a passing run.
- `defer_tests`: 43/43 passed, 0 failed, 0 ignored; 6 provenance warnings.
- `freelist_atomic_tests`: 8/8 passed, 0 failed, 0 ignored; 4 provenance warnings.
- `smp_ownership_tests`: 4/4 passed, 0 failed, 0 ignored; no warnings.
- `flush_tests`: 26/26 passed, 0 failed, 0 ignored; 20 provenance warnings.
- `lock_tests`: 6/6 passed, 0 failed, 0 ignored; no warnings.
- `smp_context_tests`: 1/1 passed, 0 failed, 0 ignored; 3 provenance warnings.
- `smp_partial_collection`: 3/3 passed, 0 failed, 0 ignored; 6 provenance warnings.
- `smp_rcu_startup`: 1/1 passed, 0 failed, 0 ignored; 6 provenance warnings.
- `smp_sheaf_retry`: 1/1 passed, 0 failed, 0 ignored; no warnings.
- `cpuhp_up_tests`: 5/5 passed, 0 failed, 0 ignored; 3 provenance warnings.

The completed targets have no failed or ignored tests and no unexpected test
names. The raw warnings are the existing integer-to-pointer provenance
warnings; they are not assertion failures. No target log contains a Miri error
or panic marker. The raw target, list, build, summary, and results files were
all inspected before disposition.

## Tested input identity

The job record names HEAD `6e0c5791b32a6427fc58ed600a0bcc16addddbfb` with
`snapshot: live`. At review, current main HEAD is identical, and both
`git diff --name-only 6e0c5791b32a6427fc58ed600a0bcc16addddbfb -- rust
tools/tests/run_miri.py` and `git status --short -- rust
tools/tests/run_miri.py` are empty. The reference checkout is still at the
required pin above. Uncommitted changes are limited to `PROGRESS.md` and
`docs/design/cpuhp-boot-state.md`; they are not Rust or Miri runner inputs.

## Disposition

The failed job was inspected and its records preserved before ACK. ACK only
clears the finished job record; it does not establish a pass. A fresh full
SLUB SMP Miri run is required when memory permits. Basalt inference retained
about 35.8 GiB RSS with about 17.2 GiB available at review, so the memory
constraint remains. Full AP/RCU online integration and live SMP/IRQ/hotplug
work remain open.
