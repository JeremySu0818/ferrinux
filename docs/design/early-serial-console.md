# Early-serial console research (not implemented)

The bounded setup `debug` unit implements only the default BIOS path. The
remaining early-serial behavior has two distinct stages and must not be closed
by the payload-side loglevel work.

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

## Current Rust boundary and next evidence needs

`rust/arch/x86/boot/compressed/src/main.rs` is intentionally silent and has no
`console_init` call; `rust/arch/x86/boot/setup.S` currently emits only BIOS for
the setup `debug` line. A future unit needs matched `earlyprintk=serial,...` and
`console=uart8250,io,...` probes in both stages, including exact UART divisor,
CR/LF bytes, option ordering, and the negative default-`console=ttyS0` control.
The 16-bit setup constraint and the separate compressed parser ABI must be
reviewed before choosing where reusable Rust logic belongs; no early-serial
implementation or parity claim is made here.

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
