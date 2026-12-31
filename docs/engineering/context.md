# Migration workflow

Keep existing Git hooks and chain the tracked check. With no configured hook,
run `git config --local core.hooksPath .githooks` on a fresh checkout.

## Maintenance

For changes confined to the three startup files, `docs/engineering/` or
`tools/tests/`, start with `python3 tools/tests/context.py --maintenance`.
Keep the active handoff command unchanged. This loads the startup files, jobs
and core guidance without kernel excerpts. Trace the affected tool and its
callers, and test acceptance and rejection. Use the same skills, staged
review and commit checks below. If scope expands, restart with the default
command before editing. Maintenance cannot supply migration or closure proof.

## Each unit

1. Use the [startup command](../../AGENTS.md) once. It selects the committed
   PROGRESS.md ranges for migration. For additional IDs use its explicit form with ranges
   found by symbol. Read any missing output, live edits and raw evidence.
   After interruption compare HEAD, index, worktree and receipts. Distinguish
   the tested snapshot from later edits and the last verified commit.
   Git cannot detect compaction. Reload even at unchanged HEAD.
   The [implementation skill](ferrinux-impl/SKILL.md) and two core pages
   arrive with the excerpts. Before editing run the command below. Add
   applicable names for indirect or planned risks. Read all emitted pages.
   Repeat after scope changes, staging and each context reload.

   `python3 tools/tests/context.py --skills`

   Routing scans loaded source and staged changes outside Markdown, dist and
   evidence. After staging a skill edit, `--skills` refreshes changed core
   and required risk pages. Each `--review` still delivers all review pages.
   Inventory includes all engineering paths. Add `interface`, `concurrency`,
   `rust-soundness` or `failure-recovery` after --skills as needed. Explicit
   names refresh pages. The hook checks delivery. Only actual observations
   support claims. For read-only audits use the skill pages directly.
2. Read the decisive branch, failure cleanup and real callers in both trees,
   including indirect dispatch. Before editing, report symbols, current owner,
   mismatch and one distinguishing input. Predict both outcomes, reproduce
   the failure and retain evidence. Run the pin for uncertain expectations.
3. Repair the earliest faulty production operation with a regression test.
   Justify added layers by ownership or integration needs. Follow
   [verification](verification.md) and [dependency closure](../../PLAN.md).
4. Keep PROGRESS.md to one active ID, a valid context command, evidence,
   remaining mismatch and next test. Switch before closure only to a registered
   unresolved prerequisite, direct or transitive. Record missing edges with
   caller evidence and include this line in the handoff.

   `Blocked OLD_ID on NEW_ID <missing input and return condition>`

5. Stage explicit inputs. Recheck risks with --skills. For Rust changes run
   the workspace gate below once per tested source snapshot. Use a unique log.
   Inspect and stage the log. Retain failed attempts. Complete all other gates.

   `python3 tools/tests/context.py --exercise docs/evidence/UNIT/RUN.log.gz`

6. Inspect the full staged diff excluding operator files. Run --review for
   the independent pass by the same agent. Read all three review pages. Challenge
   conclusions against the gate and raw evidence before --check. Repeat after
   each staging change. Review binds staged object IDs and modes. Follow
   [Commit messages](#commit-messages) for each commit. Commit implementation
   and tests before any closure commit.

```sh
python3 tools/tests/context.py --review
python3 tools/tests/context.py --check
```

## Commit messages

Before writing each message, including amendments, read the latest three
commits and recent commits for the affected paths in full. Run both commands
from the root, replacing the example path with the paths under review.

```sh
git log -3 --format=fuller -- . ':(top,exclude)prompts/**'
git log -3 --format=fuller -- rust/mm/slub/ ':(top,exclude)prompts/**'
```

For new paths, look at the parent subsystem. If fewer commits exist, read
the available ones. Never use `--oneline`, subject-only formats or truncated
messages. Use history for terminology and scope. Check technical claims
against the staged diff, pinned source and actual verification results.

Every commit, including documentation and evidence, must follow Conventional
Commits with a scope and body. Write in English.

- Use `type(scope): description`. Choose a type such as `feat`, `fix`, `test`,
  `docs`, `refactor` or `chore`. Name the affected subsystem or tool in the
  scope, reusing established names such as `slub`, `page-alloc` or `repo`.
  Start the description with an imperative verb and name the specific change.
- Leave a blank line, then explain the problem, the decision and its effect.
  Keep decisive branch conditions, ownership rules and pinned Linux symbols
  or line ranges where they explain the choice. A file list or a restated
  title is insufficient.
- Report relevant checks and their limits. Distinguish completed tests from
  retries, skips, timeouts and pending work. For evidence-only commits, say
  what the result establishes and what remains open.

## Running tests while working

Check [when to run full suites](verification.md#when-to-run-full-suites)
and reuse matching work before launching another job.
Use `tools/tests/jobs.py start` in a short foreground shell for long tests.
Leave shell background mode off and omit the trailing `&`. Supply
a purpose, concrete independent work, a result-specific follow-up and a
fresh log path.

The launcher waits for process creation. A detached worker owns the command,
log, snapshot and final exit code. A successful launch proves only that the
command started. `run` remains synchronous for scripts that require its exit
status. Detached commands have no stdin and can outlive their launching
shell. Closing the conversation does not cancel them.

Detached results persist in XDG state until reviewed. Configure a local
receiver as described in [job delivery](job-delivery.md). Notices are
retried after transport failures. A delivered message still needs review.
Use `--wake-if-idle` only when authorized to resume a normally idle session.
If the recorded
work is already done, move to the next independent operation in PROGRESS.md.
A status query, repeated review of unchanged inputs or a progress message
does not count as independent work.

On launch, continue the named implementation, caller research or review in
the same turn. Keep working through independent tasks. Do not end a turn,
loop on status, or kill a progressing suite just because it is slow. If the
next step depends on a pending result, first look for independent work.
If none is possible, record that dependency and wait for notification.
For a suspected hang, compare the last test, log progress, CPU time and
prior durations. Preserve diagnostics and the reason for any interruption.
Incomplete runs leave their gates open.

On notification or context reload, run `python3 tools/tests/jobs.py show ID`.
Inspect the exit status and raw evidence. Check counts, skipped cases and
input identity before using a result. Resume the recorded follow-up and
preserve required evidence before `python3 tools/tests/jobs.py ack ID`.
A changed snapshot needs fresh verification for the affected claim.
After an interrupted shell, check the process and logs before retrying.
`context.py` and `jobs.py list` recover the handoff even if notification
was lost. The default without a receiver is local recording only.

`--rust-snapshot` exports the staged Rust tree, VFS range data, ACPI fixtures and oracle inputs to a private
directory. Stage every intended input before launch. Use absolute external
log paths. Keep build outputs inside the snapshot. The digest covers the
exported Git entries. `matches_index` compares those entries only. Check
unstaged changes, flags and toolchains separately. Without this flag the
job runs in the live repository. Respect any shared paths, including dist/
and the workspace gate, until that job completes.

Use `python3 tools/tests/local_paths.py state` for XDG job records and
checkout receipts, or `cache` for temporary snapshots. Keep XDG roots stable.
Records allow 8 KiB each. Completion clears snapshots. ACK keeps raw logs.
Keep secrets out of arguments and notes.

## Review cadence

Check a changed boundary in the unit that introduces it. Before extending
the next feature, review how the related commits interact through shared
state and unchanged callers. For long efforts, split the review at coherent
intermediate changes. Use the last recorded review target as the next base
and carry forward unexamined paths. A missing checkpoint leaves coverage
unknown. Keep per-change checks and the separate read-only audit intact.

## Read-only audit

Read the [scope map](ferrinux-impl/references/scope.md) before selecting risks.
Use `python3 -B tools/tests/audit.py BASE TARGET` for a commit range.
Supply hashes and repeat with `--list GROUP` per group. Each line shows
a path and its touching commits. History-only paths vanished from the net diff.
Check intermediate patches and endpoint behavior. Review local edits separately.
Use the full staged scope from --review during implementation. Apply the same
method to non-code changes and newly affected dependencies.

Keep audit writes in scratch. For independent copies append `--scratch rust`
or list other needed top-level engineering inputs present at both revisions.
The tool exports archives under /tmp without running their code. Check export
completeness and build assumptions. Inspect commands before running them.
Keep inputs identical, logs separate and build outputs disposable. Add probes
only in scratch. For example, from the exported Rust workspace use
`cargo test --release --locked -p NAME` for profile-dependent behavior and
`cargo test --locked -p NAME --test TEST` for a focused host path. Apply [verification](verification.md) across
all applicable dimensions.
Leave receipts, working trees, register and operator files untouched.

## Closure review

Reload each closing ID at the tested HEAD, including cycle members. From
the root with clean reference, implementation and tooling trees run a
committed executable under tools/ or tests/ directly.

```sh
python3 tools/tests/context.py --verify ID docs/evidence/UNIT/RUN.log -- tools/PATH/TO/HARNESS ARGUMENTS
```

The harness receives `FERRINUX_ID`, `FERRINUX_REFERENCE` and `FERRINUX_REVISION`.
Run both implementations independently, reuse applicable oracles and propagate
failures. Write separate fresh JSON lines to `FERRINUX_LINUX_OBSERVATIONS` and
`FERRINUX_RUST_OBSERVATIONS`. Each object has exactly three keys.

- `input` identifies the scenario, config and seed. Match sets without duplicates.
- `internal` includes state and a nonempty ordered `path` of measured event
  objects, including failed transitions.
- `external` is a nonempty object of consumer observations.

Require two distinguishable outcomes. Types and array order matter. Inspect
the harness, call graph and log including both streams, exit status and traces.
Failure invalidates prior success. Retain attempts and invariant derivations.
Use the four printed fields in fresh proof. Cite unqualified symbols within
their ranges and a distinct production consumer. Stage proof, log and register
together and repeat steps 5 and 6. Use `Gaps none` only after full demonstration.

```text
## Acceptance <id>
Reference <full Linux commit>
Revision <full tested Ferrinux HEAD>
Configuration <architecture, config, fixture>
Upstream <path:start-end> <symbol> <observed behavior>
Implementation <rust/path:start-end> <symbol> <internal operation and owner>
Consumer <rust/path:start-end> <symbol> <production call chain and observed state>
Counterexample <input, predicted difference and both observations with log locations>
Failure <negative case, cleanup and retry outcome>
Command <exact reproducer>
Internal <memory path and ownership observations with trace locations>
External <interface behavior and coverage of each original requirement>
Constants <source of each new behavioral constant or none>
Result <comparison against every original requirement>
Log docs/evidence/<unit>/<raw log>
Gaps none
```
