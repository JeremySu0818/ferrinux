# Verification jobs

Use [the detached workflow](context.md#running-tests-while-working). Run
`python3 tools/tests/jobs.py list` from any linked checkout. Use `show ID`
to see the origin, command, raw log, exit code, and notification status.
Snapshot comparison uses the launching checkout's index and is unknown if
the checkout is gone. Keep all results until review. Use `ack ID` after
checking source identity, counts, skips, and raw logs and preserving evidence.
An ACK deletes the job record, never the external log.

## Configure one local receiver

Without a receiver, notices stay local. To connect a program, set
`FERRINUX_JOB_NOTIFY` or use `git config --local ferrinux.jobNotify EXECUTABLE`.
The executable reads a JSON object on stdin with `event` (started or finished),
`id`, `state`, `session` and `wake_if_idle`. Exit zero after accepting it.
Use the pair of ID and event to deduplicate retries. Check session ownership
and stop state before acting. Session ID is optional for a local hook.
Set `FERRINUX_JOB_SESSION` to provide one explicitly.

For a CLI implementing the local session API, configure
`git config --local ferrinux.sessionCLI EXECUTABLE` or set
`FERRINUX_SESSION_CLI`. Set `FERRINUX_SESSION_VAR` or `ferrinux.sessionVar`
to the name of its session variable. By default the adapter derives this
name from the uppercase executable stem with hyphens changed to underscores
and the suffix `_SESSION_ID`. Use a trusted executable and no shell arguments.
Environment settings take precedence. The hook takes precedence over the CLI.
The CLI must support `api GET /api/session/ID` and
`api POST /api/session/ID/synthetic -d JSON`. The adapter verifies the ID
and common Git directory and steers only terminal results. The foreground
launcher reports the start. Queued start messages could otherwise arrive
after completion and ACK. Ignore stale running messages from older workers
when the ID has already been reviewed.
It never forwards command strings, notes, or raw output.

By default delivery requests no resume. With explicit `start --wake-if-idle`,
the CLI adapter requests resume only for a successful idle transition since
launch. Unknown, interrupted, failed and archived sessions stay stopped.
The receiver must enforce manual stops at delivery time if state can change
between lookup and acceptance. A notice proves transport acceptance only.
Only a review and ACK establish that the result has been handled.

## Failure recovery

The detached worker records the real exit before notification. A separate
watcher waits on the job lock inherited by the command. Loss of the worker
without a final receipt becomes interrupted once the lock is released.
Pending completions retry with exponential backoff up to five minutes.
A lost transport response may cause repeat delivery. Startup, `--skills`,
and `jobs.py list` rescan due notices. `jobs.py dispatch` makes one explicit
pass. After a machine restart, run these commands to recover the outbox.
An unavailable recipient leaves a visible pending record for manual review.
No running daemon is required for the local registry.

## Portable inputs

`tools/ref_paths.py` resolves the reference directory beside the main checkout.
Override it with `FERRINUX_REF_ROOT`. Individual Linux, build, and configuration
overrides are `FERRINUX_REF_LINUX` (or `FERRINUX_REF`), `FERRINUX_BUILDS`,
and `FERRINUX_REF_CONFIG` (or `FERRINUX_CONFIG`). Keep the exact pin and
configuration. Set `TMPDIR` for scratch space. The gzip differential also
accepts `FERRINUX_REF_BUILD` for a single build. For direct Cargo runs from
a linked checkout set the root or a build override explicitly.
