# Setup-time `debug` early console — ABI-corrected bounded unit

## Scope

The unit implements the pinned setup-time boolean scan and BIOS output for
`arch/x86/boot/main.c:140-143`. It replaces the earlier payload-side
`serial_puts` approximation, which emitted an extra guest-serial record at the
wrong boot phase. The implementation is in `rust/arch/x86/boot/setup.S` and is
covered by the real-mode exception documented in `docs/exceptions.md`.

The scanner mirrors `arch/x86/boot/cmdline.c:100-156`, including consumed-
character mismatch behavior, the wrapper's NULL/inaccessible result, and the
`FS` side effect. The output routine mirrors `arch/x86/boot/tty.c:28-65` with
BIOS page 7, CR before LF, and register preservation. The corrected parser also
preserves `EBP`, `EDI`, `ESI`, and `EBX` and uses the pinned `calll`/`retl` ABI;
see `review-hold.md`, `abi-disassembly.txt.gz`, and
`raw-attempts/review-hold.patch.tar.gz`.

## Candidate and verification

- Image: `b02ae32264f27fad527e6ec456b3247b53512b4b4a9e5048eae4b03014669038`.
- Build record: `build-record.json` (also `build-record-abi.json`).
- Build and image verification: `build-abi.log`, `verify-abi.log.gz` — passed.
- Debug workspace job `d126b72fb4ec`: **2,628 passed**, zero failed/ignored.
- Release workspace job `7b16fb87f732`: **2,628 passed**, zero failed/ignored.
  Raw logs and exact staged identities are in `workspace-abi-inputs.txt`.
- Payload check and formatting pass with the same eight pre-existing warnings.
  Release Clippy retains the pre-existing `main.rs:41618` redundant-comparison
  error (31 warnings; `payload-clippy-release-abi.log.gz`); the earlier
  dev-profile unwinding failure is retained in `payload-clippy-abi.log.gz`.
- Targeted ABI matrix: all quiet/parser cases match after CRLF/LF normalization
  in both `-nographic` and `-serial file:` modes. `bounded-abi.log` records the
  strict bounded check. Verbose `quiet debug`, `debug`, and `debug=1` full logs
  remain **DIFF-FAIL** for the pre-existing kernel log model; their setup-line
  presence and position match.
- Enabled early serial (`earlyprintk=serial,ttyS0,115200`) remains a mismatch:
  the reference emits the setup line on the serial chardev, the candidate does
  not. Raw evidence is in `raw-attempts/early-serial-abi.tar.gz` and
  `early-serial-abi-summary.txt`.
- The first observed `flag256` matrix capture was truncated to 125 lines. Three
  unchanged-image rechecks produced complete 391-line logs, and all four pinned
  flag256 comparators returned DIFF-PASS (`flag256-recheck-summary.txt`; raw
  logs are in `raw-attempts/flag256-recheck.tar.gz`). The truncated
  matrix capture remains preserved; it is not counted as a kernel regression.
- Full Q35 matrix retry job `bd62c8044fea` passed **20/20 DIFF-PASS** on the
  same image. `reg512` used attempt 2 after one PIT retry; all other boots used
  attempt 1. Raw evidence is in `raw-attempts/q35-retry.tar.gz` and
  `raw-attempts/q35-retry-summary.txt`. The earlier failed job `3c1bc874e805`
  and its truncated capture remain archived in `raw-attempts/q35-failed.tar.gz`.

Earlier payload-side and pre-ABI attempts, including the interrupted Q35 matrix,
are preserved under `raw-attempts/`. The current targeted matrix is in
`raw-attempts/matrix-abi.tar.gz`; its probe is archived inside that file.

## Remaining gates

Enabled early-serial parsing in setup and compressed stages, compressed-stub
console output, full verbose debug/loglevel parity, capture-dependent stdio
fragments in earlier captures, and the Rust-only real-mode migration remain
open. This unit does not close the active `smp` obligation or any allocator,
NPROC, VFS, registry, or SMP gate.

Stage research for the next bounded unit is in
`docs/design/early-serial-console.md`.
