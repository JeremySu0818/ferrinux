# Setup-stage early-serial console — bounded increment

Status: setup-stage `earlyprintk` and `console=uart8250`/`uart` parsing and UART
output are implemented. The compressed-stub early console and the payload's
option-family console gate remain open. This is not full early-console, verbose
log, live-SMP, or whole-image Linux-parity closure. Base
`a3e02d0fc758d2abeb48c1f52682ff607f56f116`; pinned Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Counterexample and repair

The preserved probe `earlyprintk=serial,ttyS0,115200` produced one setup line on
the reference serial chardev and zero on the candidate. The setup scanners also
incremented the command-line offset before reading it, unlike the pinned C
post-increment. That skipped the first option, so a first-token `console=` lookup
failed while later `earlyprintk` lookups could still succeed.

`rust/arch/x86/boot/setup.S` now reads before incrementing in both scanners,
implements the valued-option state machine, parses `earlyprintk` and
`console=uart8250`/`uart`, initializes the UART with the pinned register and
divisor sequence, and emits each setup character to the selected UART after the
existing BIOS output. The compressed stub is unchanged. The real-mode exception
in `docs/exceptions.md` was revised to cover these routines.

## Verification

- The staged debug workspace passed **2,633 tests** with 424 result targets and
  no failures or ignores; see `workspace-debug.log.gz` and
  `workspace-debug-inputs.txt`.
- Release job `1543159a6b08` passed **2,633 tests** with 424 result targets and
  no failures or ignores. Its snapshot and the independently recomputed staged
  input digest are both
  `a3e2fa7cd79598c1bab50862674146bb8eabc8a016b26e1ae4e95bc826717d93`; see
  `workspace-release.log.gz` and `workspace-release-inputs.txt`.
- Final payload build and `xtask verify` passed on image
  `d538bc95cd1f3500bf5ce7dd681e2fa4af1d1d41ad21e063255711002ffb61ec`; see
  `payload-build.log`, `payload-verify.log.gz`, and
  `dist/build-record-early-serial-setup-final-20270101.json`.
- The final-image probe runner completed **48 paired cases**. All 48 setup-line
  observations matched, including negative controls; **39** cases also matched
  the exact QEMU UART trace prefix through the setup line, and **9** no-setup-line
  controls matched without a payload comparison. Coverage includes both UART
  ports, explicit and probed baud, malformed/empty values, repeated options,
  truncation, embedded whitespace and delimiter edge cases, 64-bit overflow and
  low-32-bit port wraparound, boolean first-token cases, and early-printk
  priority. Raw logs and traces are in `raw-probes.tar.gz`; `probe-summary.json`,
  `probe.log`, `probe.py`, and `verify_probes.py` reproduce and check the result.
  The first runner attempt failed only while serializing byte strings to JSON;
  `probe-harness-failed.log` retains that attempt, and the corrected rerun passed.
- `cargo fmt --check -p kernel-x86-64` passed. The standalone compressed crate's
  formatting check retains pre-existing differences in unchanged
  `rust/arch/x86/boot/compressed/src/main.rs`; `fmt-compressed.log.gz` preserves the
  diagnostic and no unrelated source was changed.
- The archived setup debug/parser controls retain their quiet/parser matches.
  The `d debug quiet` nographic difference is the already documented
  capture-artifact line, not a setup-parser mismatch. Verbose full-log parity
  remains open.
- Q35 job `8a07b5eb6be0` passed **20/20 DIFF-PASS** checks on the immutable
  final image. All eight boots reached the model; seven passed on attempt 1,
  and `reg256` passed on attempt 2 after one bounded PIT-fail timeout. Raw
  comparisons, attempts, metadata, and the manifest are in `q35-logs.tar.gz`,
  `q35-matrix.log`, `q35-summary.txt`, and `q35-manifest.txt`.

## Remaining gates

The compressed-stub early console, payload option-family console registration,
full verbose debug/loglevel parity, production live-SMP differential, and the
other registered allocator/VFS/registry obligations remain open. Multi-UART
probe payload timeouts are downstream observations, not setup-parser passes or
failures; the standard Q35 matrix is the image boot gate.
