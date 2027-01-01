# Compressed-stage early serial — bounded milestone

Status: the compressed stub's serial and video legs are implemented for the
tested Q35 path. The active `smp` obligation remains **recheck**. TDX/SEV
detection and I/O overrides, recognized EFI handover, error text, later
decompressor diagnostics, and the payload option-family console gate remain
open. This is not full compressed-console or whole-image parity closure.

## Pinned behavior and implementation

`arch/x86/boot/compressed/cmdline.c:17-31` combines `hdr.cmd_line_ptr` with
`ext_cmd_line_ptr` into a 64-bit physical pointer. `arch/x86/boot/compressed/
misc.c:435-456` initializes default I/O operations, calls `console_init`, gets
the RSDP address, and emits `early console in extract_kernel\n` through
`debug_putstr`. `arch/x86/boot/early_serial_console.c:26-157` supplies the UART
parser and initialization; `compressed/misc.c:104-154` supplies serial output
with CR before LF.

`rust/arch/x86/boot/compressed/src/early_serial.rs` implements the valued-option
state machine, wrapping `simple_strtoull`, default port-I/O operations, UART
initialization/probing, and the serial/video output legs, including VGA cell
writes, scrolling, live cursor reads, and cursor-port updates. `stub_rust_main`
calls them at the pinned positions. The no-EFI diagnostic comes from the real
EFI signature branch in `get_rsdp_addr`; recognized EFI handover is not claimed.

## Evidence and remaining gates

The serial increment's final image `31cff6ec52d889be926d01592eb0d0378ae02aaec7d261b56c9f6118842d3b9c`
passed 50 paired probes and Q35 job `9d79fe3275d4` (20/20, all boots on attempt
1). The video increment's final2 image `39f717afdfe3a22d78fb5acf54a61b7a6553216752d76cf46552fe204e262f07`
also passes build/verify and all 50 serial differentials; its framebuffer rows
through `early console in extract_kernel` match the reference. Final2 Q35 job
`27d0941303b2` passed 20/20 DIFF-PASS checks: six boots on attempt 1, with
`reg4096` and `flag4096` each on attempt 2 after one PIT flake. Nine host
regressions pass in debug and optimized release, including the unaligned
64-KiB command-line window and video wrapping/scrolling cases. Raw artifacts are
in `docs/evidence/early-serial-compressed-20270101/` and
`docs/evidence/early-serial-video-20270101/`. Pre-guard video Q35 job
`22727e167e77` is preserved separately; final2 Q35 results are in
`q35-summary.txt` and `q35-logs.tar.gz`.

Later decompression messages, TDX/SEV detection and I/O overrides, recognized
EFI handover, error-text production, and payload option-family console
registration remain open. The default golden path stays silent for compressed
debug messages because no early-serial base is selected.
