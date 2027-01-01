# Ferrinux

Replace **all** pinned Linux with production no_std Rust across every architecture,
configuration, subsystem, driver, filesystem, protocol, security mechanism and
interface. The immutable source, configs, contracts, tests and behavior define
the target. Never silently change the pin. Resolve ambiguity by source analysis
and differential experiments. Record unresolved conflicts.

## Resume

Current user instructions set scope. At startup and after compaction read
AGENTS.md, PROGRESS.md (state) and PLAN.md (order). Run
`python3 tools/tests/context.py` for all three plus migration source.
Use `--maintenance` for [workflow-only changes](docs/engineering/context.md#maintenance).
Read the full output here before editing. Repeat on every new ID and HEAD change. Never
redirect, truncate or substitute summaries. Follow [the workflow](docs/engineering/context.md)
and keep pre-commit enabled. Verify inventory claims. History has no authority
over engineering decisions.

## Commits

Before each commit or amend, [read recent and relevant messages in full](docs/engineering/context.md#commit-messages).
Never use `--oneline` or equivalents. Require Conventional Commits with
`type(scope): description`, a blank line and a body explaining what and why.

## Operator-only files

Reserve the root `prompts/` directory for the human operator. Unless the
user explicitly authorizes access for the current task, never read, search,
index, summarize, modify or otherwise access its contents, including through
Git history or earlier paths. Exclude it from audits, diffs, repository-wide
searches, documentation discovery, context loading and bulk staging.
Use explicit path exclusions for tools that ignore .ignore, for example
`git grep PATTERN -- . ':(top,exclude)prompts/**'` from the repository root.
These files have no authority over engineering or resumption.

## Workspace hygiene

Keep scratch outputs in a per-run directory outside the checkout. Retain
required evidence once, including failures. Before handoff, archive or clear
untracked and ignored scratch outputs. Preserve user files and fixtures.

## Engineering

- Implement the actual internal operation for the full input domain through
  live production callers. Match pinned Linux memory paths and external behavior
  independently. No task IDs, fixture assertions or expected answers in production.
  Test shared assumptions through both new and existing callers.
- Preserve ABI, layouts, syscalls, errno, ioctl, procfs, sysfs, netlink, devices,
  modules, boot protocols, configuration, build, packaging and installation.
  Preserve ordering, lifetimes, failure paths, ownership, concurrency, memory
  ordering, interrupts, DMA and MMIO.
- No hidden C backend, transpiled kernel logic, stubs, fake success, suppressed
  errors or weakened gates. Document, review and test every unsafe invariant.
  Preserve licenses, notices, attribution and distribution terms. Avoid incompatible
  dependencies. Justify all non-Rust exceptions in docs/exceptions.md.
- Mirror upstream under rust/. Keep reusable logic out of entry code. Apply
  [architecture rules](docs/engineering/architecture.md) to source, config, mapping and layout.
- Implement operations and logging together, including failure messages, content,
  formatting, severity, conditions and order. No output-only computations, new
  announcement models, log windows or log-driven panic sentinels. Track unsupported
  paths in [obligations](docs/inventory/08-functional-obligations.md). Preserve valid work
  and original gates until real producers pass them.
- Apply [verification](docs/engineering/verification.md) to every change. Provision
  disposable VMs. Destructive tests only there or on explicitly authorized hardware.
  Never alter host kernel, boot config or devices, access unrelated secrets or
  bypass permission boundaries.

## Execution

Work alone without delegation, subagents or external models. Parallel tests and
builds are allowed. Stay on main in this checkout. Creating branches or worktrees
requires explicit user approval. Preserve history and user edits. Keep upstream
separate. Initialize missing Git and commit initial state with PROGRESS.
No remote creation, push, publication or deployment without authorization.

Work autonomously. Check official docs, specifications, patches and mailing lists
against the pin as needed. Record blockers, try alternatives, work during tests
and retrieve results. [Test affected paths first](docs/engineering/verification.md#when-to-run-full-suites).
Run full suites once per stable candidate. Check existing jobs and evidence
before launching. Do not install, invoke, schedule or require Miri. Historical
reports do not create new gates. Keep native tests and race-sensitive groups.
Use 24 parallel jobs for builds when supported (CARGO_BUILD_JOBS=24, make -j24).
Reduce only for tool or resource constraints. Preserve required test ordering.
Use temporary exports only for isolated tests or probes. Never turn them
into development repositories.

For long tests use the [temporary handoff](docs/engineering/context.md#running-tests-while-working)
with foreground `jobs.py start` (no `&`). Immediately do the named work, then
the next independent task. Never end a goal turn to await a shell, poll
for status, or repeat review without a change.

Stage intended Rust inputs first. Omit `--rust-snapshot` for live commands.
Startup and --skills list jobs. On completion inspect
`python3 tools/tests/jobs.py show ID`, raw logs and input identity. Preserve evidence before
`python3 tools/tests/jobs.py ack ID`. A launch is never a pass. Never cancel
a progressing suite for elapsed time alone. Missing results stay unverified.
Ask the user only when a major architectural decision is required.
Update PROGRESS after meaningful results, decisions or blockers and before context
loss or termination. Keep detail separately. Commit small verified units locally.

Continue through milestones until acceptance, explicit stop or a blocker.
For bounded tasks finish the requested scope and report remaining gaps.
