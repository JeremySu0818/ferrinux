# Verification and acceptance

Record implementation depth separately from evidence and runtime reachability.
Use these terms for the exact symbol, path and configuration under test.

| Claim | Required evidence |
|---|---|
| inventory | Pinned path, symbol, configuration, Rust mapping, gaps and untested matrix cells |
| impl | Reviewed Rust path and commit, state changes, errors and downstream owner |
| build | Exact toolchains, configuration, command, build record, artifact hashes |
| test | Test inputs, expected contract, command, seed if applicable, exit status and raw log |
| diff-pass | Equivalent inputs, environment and observation points for pinned reference and Rust, results and allowed variation |
| unverified | Missing evidence or unavailable hardware, explicitly identified |

An announcement or computation solely for a message is unimplemented.
A partial model names the approximations. A functional operation requires
real allocation, registration, lifetime, state and failure transitions as
applicable. Runtime integration additionally requires a reachable caller,
consumer and independent state checks in the running kernel. A boot log
cannot establish these. Maps and historical classifications are leads.

## Independent observations

Use identical operation sequences, normal inputs, a distinguishing variation,
failure, retry and eventual progress where applicable. Trace behavior-changing
constants to Linux, ABI or configuration. Keep fixture assertions in tests.

- Internal observations follow live objects through allocation source, size,
  alignment, offsets, page backing, address translation, mapping, ownership,
  synchronization, rollback, release and reuse. Preserve identity, aliasing,
  address relationships and lifetime even when absolute addresses vary.
- External observations cover consumer results, ABI, errors, effects, ordering,
  timing constraints and required logs. Neither comparison substitutes for the
  other. Keep unobserved or deferred requirements open. Report discrepancies.
  Never adjust expectations to fit observed output.

For cross-subsystem claims, drive the producer through the consumer on the
same live objects. A separate replay cannot prove the connection. For deferred
release, hold a reader across enqueue, observe the blocked wait and retry,
then check which objects remain after a nested enqueue. Use pinned code for
the decisive reference transition. If omitting a required branch leaves the
observations unchanged, add a distinguishing case or keep the gate open.

## When to run full suites

- **During edits**, reproduce the failure and exercise the affected path,
  its neighboring control and the caller. Use a focused Miri case for quick
  feedback on an unsafe change. Finish related edits, formatting, lint fixes
  and cheap checks before launching expensive suites.
- **Before launch**, check `python3 tools/tests/jobs.py list` and existing
  evidence. Reuse an in-flight run or verified result for identical inputs.
  Compare the actual sources and dependencies, test set, runner, toolchain,
  configuration, flags and seeds. A branch name or passing count alone is
  insufficient. Keep working on independent tasks while a matching job runs.
- **At a stable candidate**, run each required full gate once. A targeted
  probe cannot satisfy a full gate. Preserve all cases and concurrency checks.
  The group command below selects the SLUB SMP suite. Adding a
  progress note or collecting evidence does not trigger it.
- **After a change**, identify which results it invalidates. Retest the
  affected targets. For example, changing only a defer test requires a fresh
  defer target. A shared allocator change can invalidate every consumer.
  If impact is uncertain, cover the full affected set. Preserve the workspace
  hook's exact HEAD and staged input requirements and all closure rules.
- **For documentation or evidence only**, run documentation and review
  checks. Do not repeat Miri, payload builds or boot matrices unless their
  inputs changed, evidence is missing for a required claim or a discrepancy
  needs investigation. An interrupted run remains unverified.

## Per change

1. Trace pinned callers, data layouts, configuration, synchronization and
   cleanup. Reproduce the mismatch. Derive independent expectations from
   upstream, including negative cases and exact errors. Preserve original
   upstream tests. Document any correction to local tests.
2. Run `cargo test --workspace --locked` in rust/ through the
   [workspace gate](context.md) for staged Rust changes. The gate checks
   exit status, a nonzero passing test count and original log against HEAD,
   pin and staged rust, tools and tests. Keep those inputs free of unstaged
   and untracked changes. A new run invalidates the previous receipt.
   In rust/ also run `cargo fmt --check -p NAME`
   and `cargo clippy --locked -p NAME --all-targets` for each touched crate.
   Require clean touched crates. For existing payload lint debt compare
   actual diagnostics with the pre-change baseline and allow no regressions.
3. For payload changes run from the project root with a unique label.

```sh
cargo run --locked -p xtask -- build --milestone "$label" --record "build-record-$label.json"
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
FERRINUX_QEMU="$PWD/../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64" \
  bash tools/tests/run_matrix.sh "$label"
```

   Keep the image immutable throughout the matrix. Require all 20 checks,
   preserve attempts and raw logs, and investigate every mismatch. Only the
   harness's bounded PIT calibration retry applies. Report retries and
   unsupported fallback separately. Preserve byte-exact regression windows.
   A window measures only its specified output.
4. Use unchanged KUnit, kselftest, external suites, ABI and boot comparisons,
   fault injection, concurrency, ordering, stress and fuzz tests as applicable.
   Match VM, disk, config, binaries, seed and inputs. Compare permitted outcome
   sets and invariants for nondeterminism. Measure timing and resources
   separately. Retain failures and reproducible cases without normalizing
   meaningful differences. Document applicability and every untested target.
5. Apply [dependency closure](../../PLAN.md) before committing. Review
   the affected ID list against actual callers, including previously closed
   rows. Each outstanding row needs an actionable check or named blocker.
   Closure evidence must identify the tested revisions, configuration,
   consumers, commands, results and remaining uncertainty.
6. Update maps/upstream-map.toml, the relevant inventory and status-map.json,
   evidence under docs/evidence/ and current state. Run
   `python3 tools/tests/check_docs.py` from the root. Preserve previous records.

## Additional checks by risk

Apply every relevant row. Tie each choice to a specific operation, predicted
difference and observed result. Document unsupported environments, alternative
evidence and the remaining gap. A delivered page or green suite alone cannot
establish coverage.

| Trigger | Probe and observation |
|---|---|
| Arithmetic, assertions, cfg or optimization-sensitive effects | Run affected crates with `cargo test --release --locked -p NAME`. Compare boundary results and state across profiles and relevant configurations. |
| Unsafe, layout or address stability | Run reachable host paths under Miri, compile-fail misuse and valid controls. Check actual target layout and caller lifetimes separately. |
| Ownership, partial effects or fallible transfer | Inject failure around publication. Observe rollback, identity, retry, teardown and reuse. |
| Shared state, callbacks or device activity | Force adverse schedules and pressure. Check permitted orders, restoration, eventual progress and hardware effects. |
| Interface or configuration | Vary representation, permissions, feature selection and error precedence through a real consumer. |
| Oracle or runner changes | Feed a known divergence, missing case and failed process. Verify rejection and retention of diagnostics. |

### Parallel Miri targets

Each independent expensive group should be a separate integration target.
For SLUB SMP put it directly in `rust/mm/slub/tests/smp_<topic>.rs`.
Use small fixtures when they exercise the full contract. Keep cases that
need the same process to expose shared state races together. Preserve
existing full suites including `sheaf_tests`. A new page-heavy case there
repeats a 65,536-page setup. Check the new group in the native test list
and with `python3 tools/tests/run_miri.py -p slub --slub-smp --list-targets`.
This preview runs no tests. The group keeps the original six required
targets and includes every direct `smp_*.rs` test. Add explicit `-t` options
for affected targets outside the group. Use the appropriate package for
other crates.

Stage the intended Rust inputs. Use the build-once runner for multiple
integration targets with a [detached worker](context.md#running-tests-while-working).
Adapt the handoff fields to the actual work.

```sh
run=$(mktemp -d)
export MIRIFLAGS='-Zmiri-ignore-leaks -Zmiri-preemption-rate=0.1'
python3 tools/tests/jobs.py start --rust-snapshot \
  --why 'Check SLUB ownership and IRQ retries under Miri' \
  --work 'Trace the next independent allocator caller against the pin' \
  --resume 'Inspect every target log and count, compare the staged snapshot' \
  --log "$run/runner.log" -- python3 tools/tests/run_miri.py -p slub \
  --slub-smp --log-dir "$run/miri"
```

The runner preserves `MIRIFLAGS` (the default is the existing
`-Zmiri-ignore-leaks` gate), builds all artifacts once, and invokes each
JSON run-info artifact directly with `cargo-miri runner`. It does not filter or
partition tests within a target: Miri/nextest per-test recompilation and the
associated cross-test race blind spot would change the validation semantics.
Check memory and active jobs before raising concurrency. A single sheaf
process exceeded 10 GiB RSS here. The 4 GiB estimate below can be low.
Prioritize unrelated work over duplicating a running target.
The pool overlaps independent targets only; an individual target remains
single-actual-CPU bound. A host `--list` pass and exact observed-test/count checks prevent a subset or
warning-interrupted test from passing silently. A target must pass every listed
test. Empty suites and any ignored tests fail the gate, even when the child
process exits successfully. All targets run, and raw logs,
`summary.txt`, and `results.json` are retained. The runner serializes suites across worktrees. Within a suite, CPU affinity,
target count and memory guide the default parallelism. `--jobs` or
`FERRINUX_MIRI_JOBS` requests a worker count subject to the memory budget.
See [job delivery](job-delivery.md) for memory settings and limitations.
See
`docs/evidence/smp-locking/miri-parallel.md` for measurements and limitations.

## Full acceptance

Requires complete baseline coverage and Rust kernel logic, audited exceptions,
reproducible builds, passing applicable unchanged and differential suites,
documented ABI compatibility, no unresolved mismatches and explicit residual
uncertainty including untested hardware and configurations. Any unimplemented
functionality precludes completion. Finite tests cannot prove universal parity.
