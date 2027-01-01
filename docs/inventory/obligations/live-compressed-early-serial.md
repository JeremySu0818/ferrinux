# Compressed-stage early serial — bounded milestone

Status: the compressed stub's serial leg is implemented for the tested Q35
path. The active `smp` obligation remains **recheck**. Video output, TDX/SEV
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
initialization/probing, and the serial output leg. `stub_rust_main` calls it at
the pinned positions. The no-EFI diagnostic comes from the real EFI signature
branch in `get_rsdp_addr`; recognized EFI handover is not claimed.

## Evidence and remaining gates

Final corrected image `31cff6ec52d889be926d01592eb0d0378ae02aaec7d261b56c9f6118842d3b9c`
builds, verifies, and boots. Fifty paired reference/candidate cases match setup
and compressed observations, with 45 exact UART trace prefixes through
`early console in extract_kernel` and five silent controls. Seven host parser
regressions pass in debug and optimized release, including the unaligned
64-KiB command-line window case. Raw artifacts are in
`docs/evidence/early-serial-compressed-20270101/`. Corrected Q35 job
`9d79fe3275d4` passed 20/20 DIFF-PASS checks with all eight boots on attempt 1;
see `q35-summary.txt` and `q35-logs.tar.gz`.

The compressed video leg, TDX/SEV detection and I/O overrides, recognized EFI
handover, error-text producer, later decompression messages, and payload
option-family console registration remain open. The default golden path stays
silent because no early-serial base is selected.
