# Setup video-mode and compressed video output — bounded increment

Status: the setup mode-preservation bug and the compressed serial/video output
legs are implemented for the tested Q35 path. Later decompression diagnostics,
TDX/SEV detection and I/O overrides, recognized EFI handover, error text, and
the payload option-family console gate remain open. This is not full video,
verbose-log, live-SMP, or whole-image Linux-parity closure. Base
`89fdbba3ce56d313f63896392711d9a9788f3bad`; pinned Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Counterexamples and repairs

1. `set_basic_mode` saved the BIOS-queried mode in `%dx` and then called
   `bios_zero`, which cleared `%dx`; the following mode set used zero. The live
   candidate had `orig_video_mode=0` and a blank framebuffer, while the
   reference had mode 3 and the SeaBIOS/setup text. `rust/arch/x86/boot/setup.S`
   now preserves the mode in `%bp` across `bios_zero` and restores the caller's
   `%bp` on return.
2. The compressed Rust `__putstr` implementation had only the serial leg. The
   reference wrote `No EFI environment detected.` and
   `early console in extract_kernel` into VGA rows 9 and 10; the candidate had
   no corresponding video cells. `early_serial.rs` now initializes video
   globals from live screen_info, writes character cells with wrapping and
   scrolling, preserves attributes, updates `orig_x/orig_y`, and updates the
   hardware cursor after the serial leg.

## Verification so far

- Setup-fix-only probe image `3f42381a390d56d75fa3210f0ad3d4da99d0e0a63a2228a46cb1fd4df02c631a`
  restored the SeaBIOS banner and setup row and produced mode 3 with 80x25
  geometry. Combined probe image `6ccb48cc58afc7f6dd5603b79a599083a80a97b62cce25f030d778631e539801`
  matched the reference framebuffer rows 0 through 10 through
  `early console in extract_kernel`; reference-only later decompression rows
  are not claimed as matched.
- Final2 image `39f717afdfe3a22d78fb5acf54a61b7a6553216752d76cf46552fe204e262f07`
  passes build and `xtask verify`; its framebuffer capture and all 50 paired
  serial differentials also pass (45 exact UART trace prefixes and five silent
  controls). See `payload-build-final2.log`, `payload-verify-final2.log.gz`,
  `dist/build-record-early-serial-video-final2-20270101.json`, and
  `framebuffer/final2/`. The pre-guard image `e0dd9d7c…` and its artifacts are
  retained separately as `payload-build-pre-guard.log`,
  `payload-verify-pre-guard.log.gz`,
  `dist/build-record-early-serial-video-pre-guard-20270101.json`, and
  `framebuffer/pre-guard/`.
- Nine host regressions pass in debug and optimized release: seven parser
  cases plus video wrapping/scrolling, live cursor rereads, attribute
  preservation, and zero-geometry silence. Target Clippy retains only the
  pre-existing warnings.
- The final2 staged debug workspace passed **2,633 tests** (see
  `workspace-debug-final2.log.gz` and `workspace-debug-final2-inputs.txt`). Release job `b22e054effe8` also passed
  **2,633 tests** with the matching staged digest; see
  `workspace-release-final2.log.gz` and `workspace-release-final2-inputs.txt`.
  Earlier guarded and pre-guard workspace logs are retained separately.
- Raw monitor captures are in `framebuffer/`; `capture_framebuffer.py`
  reproduces the paused-QEMU/pmemsave method. Pre-guard Q35 job `22727e167e77`
  is preserved separately. Final2 Q35 job `27d0941303b2` passed **20/20
  DIFF-PASS** checks: six boots on attempt 1, with `reg4096` and `flag4096` each
  on attempt 2 after one PIT flake. See `q35-summary.txt` and `q35-logs.tar.gz`.

The compressed video leg does not implement later decompression messages,
TDX/SEV paths, recognized EFI handover, error text, or payload console
registration. Those remain open. Downstream `console=uart8250` research is
retained separately in `payload-gate/` and is not part of the video parity
claim.
