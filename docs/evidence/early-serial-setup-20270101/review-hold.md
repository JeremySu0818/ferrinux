# Adversarial review hold — setup-stage early serial

Scope: the staged `rust/arch/x86/boot/setup.S` parser/UART increment, its E-001
exception and design/inventory updates, and the bounded raw evidence in this
directory. The compressed stub and payload console implementation are explicitly
outside the claimed setup-stage boundary.

## Source deductions and discriminating observations

- The valued scanner follows `arch/x86/boot/cmdline.c:28-92`, including last
  match, whitespace/NUL handling, output truncation, and the wrapper's FS side
  effect. Both scanners read before incrementing, matching the C post-increment.
- The boolean scanner retains the pinned consumed-character transitions. In
  particular, a short mismatched word can suppress a later valid token; the
  `d debug`, `de debug`, and `debu debug` controls are not tokenizer cases.
- The UART routines follow `early_serial_console.c:26-157` and `tty.c:28-65`:
  LCR/IER/FCR/MCR writes, signed baud division, divisor-latch access, baud probing,
  BIOS output followed by serial output, and CR before LF.
- Final-image paired probes cover both UART ports, first-token and repeated
  options, empty/malformed values, embedded whitespace, truncation, 64-bit
  overflow, low-32-bit port wraparound, and early-printk priority. The raw archive
  contains the independent reference and candidate executions, not a shared
  expected-value oracle.

## Surviving alternatives and unobserved boundaries

The probes do not establish behavior for a NULL/inaccessible command-line
pointer, the 64-KiB scanner boundary, or a UART that never raises transmitter
ready; those require different producers or hardware and remain unobserved.
They do not implement or verify the compressed parser's combined 64-bit command
line pointer, the compressed `extract_kernel` output, the payload option-family
console gate, or full verbose log parity. Multi-UART probe payload timeouts are
not used as setup-stage evidence.

The first probe-runner attempt failed while writing JSON and is retained as
`probe-harness-failed.log`; the corrected final archive was independently
verified. Q35 job `8a07b5eb6be0` subsequently passed 20/20 DIFF-PASS checks on
image `d538bc95cd1f3500bf5ce7dd681e2fa4af1d1d41ad21e063255711002ffb61ec`; all
eight boots completed, with `reg256` on attempt 2 after one bounded PIT-fail
timeout. The raw result and retry are preserved in `q35-logs.tar.gz`.
