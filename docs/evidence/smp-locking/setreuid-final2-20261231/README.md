# Final2 `setreuid` candidate

This directory contains the pool-slot-fail-closed candidate's build, workspace,
and live differential evidence for image
`13776c262ad73f7cfcaf416abe53c3db213d3b1a1941bf67124ad258964c2579`.

- Build job `434d9b79f4a7`: exit 0; `xtask verify` and image round-trip pass.
- Workspace job `e6d6bdada950`: 2,461 passed, zero failed/ignored, exit 0.
- Live probe job `04ec2deace72`: 42-line normalized DIFF-PASS.
- Q35 matrix job `b2bfad5e50ff`: 20/20 passed; `reg2048` needed one documented
  PIT retry, and the other seven boots were first-attempt successes.

The 42-line comparison is limited to the `SETREUID:start`/`SETREUID:done`
window; shutdown parity is not claimed. The exact memblock-estimated NPROC
producer remains an open gate because the Rust producer uses the buddy counter
while pinned `fork_init` uses the flag-sensitive memblock estimate. See
`docs/inventory/obligations/setreuid-prerequisites.md` for all remaining
boundaries and the preserved earlier attempts.
