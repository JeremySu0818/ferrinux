# Early-serial console research and bounded setup increment

The setup-stage `debug` unit now includes the pinned valued-option parser and
UART output path. The compressed-stub early console remains unimplemented, and
the payload option-family console gate is separate; neither is closed by the
setup increment or by payload-side loglevel work.

## Pinned producers

- `arch/x86/boot/early_serial_console.c:8-157`: default port `0x3f8`, default
  baud 9600, `earlyprintk` parsing, and fallback `console=uart8250,io,...`
  parsing. `early_serial_init` programs the UART and sets `early_serial_base`.
- `arch/x86/boot/tty.c:28-65`: every setup `putchar` emits to BIOS and, when
  `early_serial_base != 0`, also to that UART; LF is recursively preceded by CR.
- `arch/x86/boot/compressed/misc.c:104-154,435-456`: the decompressor has its
  own serial/video `__putstr`, calls `console_init`, then emits
  `early console in extract_kernel` through `debug_putstr`.
- `arch/x86/boot/compressed/cmdline.c`: the compressed parser uses the combined
  64-bit command-line pointer, unlike the setup wrapper's low-32-bit/inaccessible
  checks. The boot boolean state machine must not be replaced by `NextArg` token
  semantics.

## Current Rust boundary and remaining gates

`rust/arch/x86/boot/setup.S` now performs the setup-stage `earlyprintk` and
`console=uart8250`/`uart` parsing, initializes the UART with the pinned register
and divisor sequence, and emits setup characters to BIOS and the selected UART.
Bounded Q35 probes compare exact setup-line bytes and the serial trace through
that line at both `0x3f8` and `0x2f8`; see
`docs/evidence/early-serial-setup-20270101/`.

`rust/arch/x86/boot/compressed/src/main.rs` remains intentionally silent and has
no `console_init` call. The compressed early console, its separate 64-bit
command-line pointer wrapper, and the payload option-family console gate remain
open. The setup increment does not claim full early-console, verbose-log, or
whole-image Linux parity. The 16-bit setup constraint and the separate
compressed parser ABI must be reviewed before choosing where reusable Rust
logic belongs.

## Parser and UART requirements for the next unit

Early-serial selection uses `arch/x86/boot/cmdline.c:28-92`
`__cmdline_find_option`, not the boolean scanner or `NextArg`: it returns the
last matching valued option, applies the C whitespace/NUL and 64-KiB bounds,
and preserves the pinned output-buffer truncation semantics. The setup wrapper
and compressed wrapper have different pointer accessibility rules and must be
tested separately. UART setup also needs the exact LCR/IER/FCR/MCR and divisor
sequence from `early_serial_console.c:26-44`, including default baud 9600 and
the `console=uart8250,io,...` fallback. Host-side C-oracle cases should cover
repeated options, empty values, malformed values, quotes, whitespace, truncation,
and both pointer wrappers before any QEMU parity claim.
