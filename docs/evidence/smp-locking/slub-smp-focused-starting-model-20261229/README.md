# Focused corrected-RCU SLUB Miri checks — 2026-12-29

Job `aef31a7429c2` passed with exit `0`, ended at `1798548151.8662658`, and
its completion notice was delivered. The raw result is **7/7 passed, 0 failed,
0 ignored, 7 expected**.

- `smp_rcu_startup`: 1/1 passed, 0 failed, 0 ignored; 6 existing
  integer-to-pointer provenance warnings.
- `smp_context_tests`: 1/1 passed, 0 failed, 0 ignored; 3 provenance warnings.
- `cpuhp_up_tests`: 5/5 passed, 0 failed, 0 ignored; 3 provenance warnings.

Expected and observed test names match exactly in `results.json`; every target
has a final `test result: ok` line and no error or panic marker. The raw build,
list, target, summary, and results files are preserved in
`passed-miri-raw.tar.gz`; the original runner output is `runner.log`.

This is a focused caller check, not the full SLUB SMP group and not a Miri run
of the new RCU `boot_concurrency` regression. The complete 149-test SLUB SMP
 gate, payload build/verify, and QEMU matrix remain open.

## Tested input identity

The job used a live snapshot with base HEAD
`6e0c5791b32a6427fc58ed600a0bcc16addddbfb`; current main HEAD and reference
HEAD remain that base and pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
The tested live Rust content is the corrected nine-file `cpu_started`/
`beenonline` model, not the superseded three-file candidate. `build.log` shows
the RCU rebuild after `kernel/rcu/src/lib.rs` changed at
`1798548056.288636258`, exactly matching that file's current mtime. All nine
changed files predate job launch and remain staged; there are no unstaged or
untracked Rust, `tools`, or `tests` inputs. `input-identity.txt` records every
index blob and worktree SHA-256.

## Disposition

The raw pass evidence was preserved before ACK. ACK clears only the finished
job record. It does not close the full SLUB SMP Miri gate or establish complete
AP/RCU offline/online, live SMP/IRQ/hotplug, payload, or whole-rewrite behavior.
