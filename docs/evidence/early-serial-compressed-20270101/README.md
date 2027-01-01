# Compressed-stage early serial — bounded increment

Status: the compressed stub's serial leg is implemented for the tested Q35
path. Video output, TDX/SEV detection and I/O overrides, recognized EFI
handover, error text, later decompressor diagnostics, and the payload
option-family console gate remain open. This is not full compressed-console,
verbose-log, live-SMP, or whole-image Linux-parity closure. Base
`18056ed168ba87bef14b2adc57c37d5c991d3a21`; pinned Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Counterexample and repair

On the committed setup-stage image, the reference emitted
`early console in setup code`, `No EFI environment detected.`, and
`early console in extract_kernel` for
`console=ttyS0 panic=-1 debug quiet earlyprintk=serial,ttyS0,115200`; the
candidate emitted only the setup line before payload output. The pinned
`compressed/misc.c:435-456` sequence calls `console_init`, gets the RSDP
address, and emits the extract-kernel line. `stub_rust_main` skipped all three
producers.

`rust/arch/x86/boot/compressed/src/early_serial.rs` now implements the combined
64-bit command-line reader, valued-option state machine, wrapping
`simple_strtoull`, default port-I/O operations, UART initialization/probing,
and the serial output leg. `stub_rust_main` calls it at the pinned positions.
The no-EFI message comes from the real EFI signature branch in
`get_rsdp_addr`; recognized EFI handover is not claimed.

A later adversarial review found that the first compressed reader used a
64-KiB offset from the pointer rather than the pinned segment-relative `cptr`
bound. The reader now uses `cptr = cmdline_ptr & 0xf` and
`fs = (cmdline_ptr >> 4) << 4`; the unaligned host regression distinguishes the
old and corrected windows. `c-oracle/` contains the evidence-only host build of
the pinned `cmdline.c`; its result is `len=65521 output=AAAAAAA`.

## Verification so far

- The first rebuilt probe image `b8b12a55a282fbabff62858f13018fb9a126a9bf2ebe1d397ba6d4c43e3bd86a`
  produced the exact 92-byte serial prefix through
  `early console in extract_kernel\r\n`; all 216 UART trace events through that
  line matched the reference. Pre-boundary image
  `4d53177a3ed409b5ac438a1460f54cac87fa79b1a72b806e204a56bf13bdd144`
  also passed build and `xtask verify`; its logs are retained as
  `payload-build-pre-boundary.log` and `payload-verify-pre-boundary.log.gz`.
- Final corrected image `31cff6ec52d889be926d01592eb0d0378ae02aaec7d261b56c9f6118842d3b9c`
  passes build and `xtask verify`; the complete matrix was rerun on that image
  with the same results. See `payload-build.log`, `payload-verify.log.gz`, and
  `dist/build-record-early-serial-compressed-final-boundary-20270101.json`.
- The final-image 50-case matrix matched setup and compressed observations in
  every case. **45** cases matched the exact UART trace prefix through the
  extract-kernel line; **5** silent controls matched without a payload
  comparison. Coverage includes both UART ports, explicit/probed baud,
  malformed/empty values, repeated options, truncation, whitespace and
  delimiter cases, 64-bit overflow, low-32-bit port wraparound, boolean
  first-token cases, early-printk priority, and plain default debug/quiet
  controls.
- Single-UART default debug and quiet controls both exit 99 with the init
  completion marker. Repeated/invalid console forms still expose the known
  downstream payload console gate and are not claimed as boot-parity controls.
- The final staged debug workspace passed **2,633 tests** with 424 result
  targets; see `workspace-debug-final.log.gz` and `workspace-debug-inputs.txt`.
  Release job `c5819e2f88c2` also passed **2,633 tests** with the matching
  staged digest; see `workspace-release.log.gz` and
  `workspace-release-inputs.txt`. Earlier corrected and pre-boundary workspace
  logs are retained separately.
- Seven host parser regressions pass in debug and optimized release using direct
  `rustc --test` harnesses, including the unaligned segment-relative 64-KiB
  command-line window counterexample. The Cargo integration-test attempt also tried to
  build the `no_std` binary for the host and hit the existing unwind limitation;
  `cargo-host-attempt.log` and the initial incorrect-expectation log
  (`host-test-expectation-failure.log.gz`) are retained as failed attempts, not
  hidden. Final host logs are `host-tests-debug.log.gz` and
  `host-tests-release.log.gz`.
- Final `raw-probes.tar.gz`, `probe-summary.json`, and `probe.log`, together with
  `probe.py` and `verify_probes.py`, preserve and independently check the raw
  reference and candidate executions. The pre-boundary artifacts are retained
  separately as `raw-probes-pre-boundary.tar.gz`,
  `probe-summary-pre-boundary.json`, and `probe-pre-boundary.log`.

Pre-boundary Q35 job `e7f59eb8c7d8` is preserved separately. Corrected Q35 job
`9d79fe3275d4` passed **20/20 DIFF-PASS** checks with all eight boots on
attempt 1 and no PIT retries; see `q35-matrix.log`, `q35-summary.txt`,
`q35-logs.tar.gz`, and `q35-manifest.txt`. The compressed video leg, TDX/SEV paths,
recognized EFI handover, error-text producer, later decompression messages,
and payload option-family console registration remain open.
