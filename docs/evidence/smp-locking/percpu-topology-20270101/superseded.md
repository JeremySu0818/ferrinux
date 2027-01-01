# Superseded verification snapshot

Job `61a8b6c2d76b` exited `0` with 2,664 passing tests and no failures or
ignores.  Its raw log and driver receipt are preserved as
`workspace-debug-superseded.log.gz` and `workspace-debug-superseded-job.log`.

The tested staged-input SHA256 was `f4eade8b846533545a73a8ba1dec58362241f8fbcc2ee1f73f17207004ace8df`.
It matches the index at completion, but not the subsequent worktree edit that
replaced the new snapshot loop with an iterator to remove a new Clippy warning.
This result is therefore **superseded and is not acceptance evidence** for the
final per-CPU topology candidate.  A fresh debug/release pair and Q35 matrix
are required on the corrected source.
