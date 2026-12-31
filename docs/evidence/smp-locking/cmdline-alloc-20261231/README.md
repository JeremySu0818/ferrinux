# Command-line buffer allocation milestone

Candidate image: `c03658318be53ceb96d65a2b1088b43d971ddb5564168b8fa7f2db65bb7e7398`.
Base Ferrinux revision: `960693a4dbce31abafc872c59a3126d5b4a8f1f3`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Bounded operation

Pinned `setup_command_line` allocates saved and static command-line buffers with
`memblock_alloc_or_panic(..., SMP_CACHE_BYTES)`, then copies the command line.
Rust previously read the zeropage directly and did not reserve those buffers.

For the pinned `CONFIG_BOOT_CONFIG=n` and `CONFIG_CMDLINE_BOOL=n` configuration,
the extra inputs are null. The Rust `f_setup_command_line` path now:

- allocates and zeroes each buffer through the live memblock producer with
  64-byte alignment and the current limit;
- installs each pointer before the second allocation, matching C's failure
  ordering;
- copies both buffers only after both allocations succeed, then publishes the
  ready state; and
- uses the saved buffer for the command-line echo and the static buffer for
  initcall-blacklist parsing, with a bounded zeropage fallback for earlier
  callers.

The implementation rejects an unterminated `COMMAND_LINE_SIZE` input instead of
reading past its local array. Allocation failure remains fail-loud and does not
publish the ready state. Other direct zeropage readers remain separate migration
work and are not claimed as converted.

## Verification

- Corrected target build job `63c4f72f22ca` and `xtask verify` pass on the
  immutable image above; see `build-job.log`, `build-record.json`, and
  `verify.log`. The earlier build `87a2d4e50c8c` is preserved under
  `attempts/superseded-build/` because its copy/failure ordering was corrected.
- Workspace job `27fda5d88bdb`: **2,532 passed**, zero failed, zero ignored,
  across 412 result groups. The original log embeds the exact staged Rust diff.
- Q35 matrix job `53d7834c3c71`: **20/20 DIFF-PASS**. All eight boots reached
  the model on attempt 1, with no retries and no model panic sentinel. Complete
  comparisons, metadata, attempts, and raw logs are under `matrix/`.
- Target Clippy and formatting checks complete with the crate's existing
  warnings and no diagnostics in the new command-line code.

## Live witness and open boundary

Both NPROC probes completed with identical command-line echo and matching
`RC=0`, `BADRC=-22`, and `NULLRC=-14`. Initial values remain reference `7881`
versus Rust `8029`; this is still a **DIFF-FAIL**, not a parity claim. See
`nproc-probe/differential.json` and its raw logs.

The controlled `geometry-rust/` dump confirms `ready=1`, two distinct 31-byte
buffers with the expected contents and NUL terminators. The snapshot estimate is
`0x7d778` pages, one below the prior candidate's `0x7d779`, while the resulting
NPROC limit remains `8029` by the pinned integer formula. The diagnostic job
`5c09b6d0a8ab` was an intentional GDB kill with exit `4`, not a passing boot.

Allocation failure was source-reviewed but not induced in Q35. Other direct
zeropage consumers, exact NPROC/reservation geometry, other early producers,
VT8237 RESUME_EARLY, and general VFS/SMP gates remain open. No synthetic
reservation or hard-coded NPROC result is used.
