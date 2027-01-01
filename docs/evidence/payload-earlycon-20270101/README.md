# Payload earlycon research and verification

Status: **partial implementation; Q35 passed, remaining boundaries open**.

## Candidate and host gates

- Final2 image: `dist/ferrinux-mb1-x86_64.bin`
- SHA-256: `a74f50b40ed46d34b8573e3a24335fb2e96d6018e4dab708238dea3821e55d50`
- `xtask verify` completed on that exact image.
- Debug and optimized-release tests for `printk` and `drivers-tty` pass, including
  earlycon decoding, MMIO widths/register shifts, mapping failure, port selection,
  divisor probing, bootconsole handoff, and match-fault regressions.
- Clippy passes for `printk` and `drivers-tty`; explicit formatting checks pass for
  the changed files.
- Final2 debug workspace job `cd9ecbbc639e` exited 0 with `matches_index: true`:
  425 result targets, **2,644 passed**, zero failed and zero ignored. The unmodified
  log is `workspace-final2-debug.log.gz`; its inputs are in
  `workspace-final2-debug-inputs.txt`.
- Final2 release workspace job `892155ddec6c` also exited 0 with `matches_index: true`:
  425 result targets, **2,644 passed**, zero failed and zero ignored. Its unmodified log
  is `workspace-final2-release.log.gz`; inputs are in `workspace-final2-release-inputs.txt`.
- Final2 matched differentials confirm byte-identical default output and matching payload
  windows for both earlycon names, omitted/empty options, invalid clocks, repeated tokens,
  and the name-only fault. Low MMIO handoff and silent alternate-port controls also match.

## Matched boot research

Raw paired logs are retained under `/tmp/opencode/payload-earlycon-*`. The implemented
paths were checked against the pinned reference for:

- default `console=ttyS0 debug quiet` (byte-identical output on the matched control);
- `console=uart8250` and `console=uart` with `io,0x3f8,115200`;
- omitted options, present-empty options, valid and invalid clocks, parity and flow
  options, repeated tokens in both orders, malformed types/addresses, and name-only
  NULL-options faults;
- low MMIO `0x3f8` registration/handoff and the tested other MMIO address forms;
- verbose earlycon/real-console enabled and disabled event ordering.

For valid earlycon cases, the payload window from `Command line:` onward matches the
reference. The candidate still lacks the reference's later compressed-decompression
messages and has a different build banner; those are separate open gaps, not hidden by
this comparison. A group of timeouts observed while two 24-job workspace suites were
running was rechecked after they finished and passed; it is retained as a load-related
PIT-flake investigation, not used as a pass by itself.

## `ttyS` options follow-up

The follow-up image is `1fba0850a899cc38692cf2b46ccb360ced530398c117c736f58ff46eda1a0573`.
Debug job `fc2c080bff1b` and release job `a49dd71c36dd` each passed 2,645 tests with
`matches_index: true`. Final matched probes pass for `console=ttyS0,115200n8`,
`console=ttyS0,9600`, `console=ttyS1`, the original default, and earlycon controls.
The nonzero-index host regression covers port 1 setup and the `ttyS1` enabled event.
Q35 job `3670cf4643f7` passed 20/20 with all eight boots on attempt 1 and no retries;
the fresh final exercise also passed 2,645 tests (`workspace-ttyS-options-exercise.log.gz`).

## Remaining boundaries

Exact mapping outside the compressed stub's flat 64-GiB identity map (including the
64-GiB boundary), MMIO cache-attribute parity, live non-COM1 hardware readback, full
CTS flow-control waits, later compressed decompression messages, ttynull/devname and
registry-capacity cases, and live SMP/differential gates remain open. Final2 Q35 job `0b92a409b0e1` passed **20/20 DIFF-PASS** checks. All eight boots reached
init on attempt 1 with no PIT failures or retries; the raw archive is `q35-logs.tar.gz`
and its identity is in `q35-summary.txt`. No full console, MMIO hardware, or rewrite
completion is claimed.
