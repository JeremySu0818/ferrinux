# Adversarial review hold — setup and compressed video

Scope: `rust/arch/x86/boot/setup.S:set_basic_mode`, the compressed
`early_serial.rs` video state and `stub_rust_main` callers, host regressions,
and the raw framebuffer/serial evidence in this directory.

## Source deductions and discriminating observations

- The setup query result must survive `bios_zero`; `%dx` is cleared, while
  `%bp` is not. Preserving the mode in `%bp` and restoring the caller's `%bp`
  matches the pinned local-variable lifetime and fixes mode 0 versus mode 3.
- Compressed video initialization reads the live setup-produced mode, columns,
  and lines. `__putstr` performs serial output first, then reads the live
  cursor, writes character cells with wrapping/scrolling, preserves attribute
  bytes, writes `orig_x/orig_y`, and updates the hardware cursor.
- The zero-geometry early return prevents `lines - 1` underflow in direct
  `put_bytes` calls and matches the pinned video early return.
- The pre-fix capture has mode 0 and a blank candidate framebuffer. The
  setup-fix capture restores SeaBIOS/setup text and mode 3 / 80x25. The
  combined and final captures match reference rows 0 through 10 through
  `early console in extract_kernel`; later reference rows are separate
  decompression producers.
- Fifty paired serial differentials pass with 45 exact UART trace prefixes and
  five silent controls. Nine host regressions pass in debug and optimized
  release, including the unaligned 64-KiB command-line window and video
  wrapping/scrolling, live cursor, attribute, and zero-geometry cases. The
  pinned-C boundary oracle returns `len=65521 output=AAAAAAA`.

## Surviving alternatives and unobserved boundaries

Later decompression messages, TDX/SEV detection and I/O overrides, recognized
EFI handover, error-text production, and payload option-family registration
remain open. A mapped above-4-GiB command-line producer and a UART that never
raises transmitter ready are not established by these probes. Monitor stops
can occur after later reference output, so only the row prefix through the
extract-kernel line is claimed.

Failed Cargo host-test and incorrect-expectation attempts are retained. Raw
serial logs are gzip-preserved to retain CRLF bytes. Pre-guard and guarded
workspace attempts are retained separately from final2.

Pre-guard Q35 job `22727e167e77` passed 20/20 with `reg256` on attempt 4 after
three PIT flakes; its raw result is preserved separately and is not the final2
gate. Final2 Q35 job `27d0941303b2` passed 20/20 DIFF-PASS checks: six boots on
attempt 1, with `reg4096` and `flag4096` each on attempt 2 after one PIT flake.
Its raw result is preserved in `q35-logs.tar.gz` and `q35-summary.txt`.
