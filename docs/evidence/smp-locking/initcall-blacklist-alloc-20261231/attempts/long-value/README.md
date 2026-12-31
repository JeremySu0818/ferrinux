# Long single-token probe (attempt; not an acceptance differential)

Jobs `782694dd8a3d` and `a46140874a9b` (reference) and `df83fd66dbc6` and
`4caabb9c0211` (current Rust) used equal 1,850-byte command lines. The
reference completed with `NPROC:done`; both Rust boots timed out after 60
seconds. The raw logs, metadata, runner receipts, exact append files, and job
receipts are retained here.

The reference empty-blacklist and dotted-control cases both reported
`CUR=MAX=7880`, so the NPROC observer did not distinguish them. The Rust logs
end with the pre-existing `FERRINUX-PANIC-MODEL: cmdline/log-buffer window out
of model` because the 1,850-byte command line exceeds that bounded window.
These are preserved failed/negative attempts, not DIFF-PASS evidence and not a
reason to weaken the command-line gate.

The next probe uses eight comma-separated tokens below 1,000 bytes total. It
keeps the existing eight-entry Rust capacity while producing multiple real
node/string allocations in the pinned handler.
