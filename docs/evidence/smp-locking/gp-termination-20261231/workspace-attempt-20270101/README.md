# Workspace invocation attempt

Job `872f235d8e4e` exited 1 before running Cargo. The selected log path
`docs/evidence/smp-locking/gp-termination-20261231/workspace.log.gz` already
existed from the earlier bounded signal-state unit, and `context.py --exercise`
requires a fresh path. The raw launcher output is `attempt.log`; no workspace
tests ran and no passing result is claimed. The next invocation uses a fresh
log path.
