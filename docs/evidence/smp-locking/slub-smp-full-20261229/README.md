# Full SLUB SMP Miri group — 2026-12-29

Base implementation: `48a1f6a0753bd8998eae8fdbcc6a59d5996bae0e`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Status: failed after partial targets (exit -15); no full-group result, SMP
closure, or live scheduler/IRQ/hotplug claim. See `failure-review.txt` and the
preserved raw archive.

Job `6eec72a6b67e` runs `python3 tools/tests/run_miri.py -p slub --slub-smp
--jobs 1` with `FERRINUX_MIRI_RESERVE_MIB=2048` and
`FERRINUX_MIRI_WORKER_MIB=11264`, matching `docs/engineering/job-delivery.md`.
The target preview selects `sheaf_tests`, `defer_tests`,
`freelist_atomic_tests`, `smp_ownership_tests`, `flush_tests`, `lock_tests`,
`smp_context_tests`, `smp_partial_collection`, `smp_rcu_startup`, and
`smp_sheaf_retry`.

The result is not claimed yet. Inspect every target's expected and observed
test names, counts, ignored cases, warnings, raw logs, and live input identity
before ACK. Preserve the complete result set, including any failure or skip.

## Coverage map (preview, not a result)

- `sheaf_tests`: sheaf ownership, refill, flush, and allocator transitions.
- `defer_tests`: deferred queue ownership, retry, and IRQ-work handoff.
- `freelist_atomic_tests`: atomic pair snapshots, detach, and record readers.
- `smp_ownership_tests`: shared owner acquisition and migration guards.
- `flush_tests`: CPUHP offline/rollback and per-CPU flush behavior.
- `lock_tests`: lock and interrupt-state transitions.
- `smp_context_tests`: caller/GP per-CPU projection.
- `smp_partial_collection`: shared partial-list ownership and refill fallback.
- `smp_rcu_startup`: caller CPU availability and RCU startup gating.
- `smp_sheaf_retry`: detached-tail retention and retry ordering.

The group does not establish real scheduler execution, IRQ interleaving,
CPU hotplug, a complete AP online transition, or lockless non-pair readers.
Those remain separate obligations even if every host target passes.

## Progress review (not a result)

The job remains active. `runner.log` contains only `Waiting for repository
Miri slot`; `sheaf_tests.log` has 17 started tests, 16 completed with `ok`, and
`oversize_charged_storage_release_ownership` in progress. The expected set is
51 tests, with 34 not started. Neither `summary.txt` nor `results.json` exists.
The Miri child was using 99.8% CPU and about 13.4 GiB RSS. A prior 51-test
`sheaf_tests` run completed in 10,960.835 seconds
(`../rcu-slab-overflow-20261228/shared-lock-20261228/defer-before-summary.txt`),
so elapsed time alone is not a hang or cancellation reason. Live Rust must not
be changed until this snapshot finishes; then inspect every target's expected
and observed names, counts, skips, warnings, raw logs, and input identity.

## Notification transport

Configured the documented local receiver with `ferrinux.sessionCLI` set to
`/home/jeremy/.local/bin/opencode` and `ferrinux.sessionVar` set to
`OPENCODE_SESSION_ID`. `job_notify.route` resolves to API session
`ses_d404ac380ffeFAh0fF2kZAKEBK`; a read-only `opencode api GET` confirmed that
the session belongs to `/home/jeremy/ferrinux`. This configures delivery only;
it is not a test result or an ACK.
