# Adversarial review hold — compressed early serial

Scope: `rust/arch/x86/boot/compressed/src/early_serial.rs`, its `stub_rust_main`
caller, host parser regressions, and the bounded raw evidence in this directory.
The claim is limited to the compressed serial leg through
`early console in extract_kernel`.

## Source deductions and discriminating observations

- The compressed reader combines the low and high command-line words and reads
  physical bytes with wrapping 64-bit addresses. It does not inherit the setup
  wrapper's low-32-bit accessibility check or real-mode FS segment model.
- The valued scanner preserves last-match, whitespace/NUL, truncation, and
  consumed-character behavior. `simple_strtoull` wraps at 64 bits; callers keep
  the low 32 bits for the pinned C `int` destinations.
- UART initialization, baud probing, signed/unsigned division, transmitter
  timeout, and CR-before-LF ordering mirror the pinned routines. The default
  I/O function-pointer shape is installed at the pinned `init_default_io_ops`
  position.
- The no-EFI message is produced by the EFI signature branch, and the extract
  line is emitted at the existing `debug_putstr` position. The final-image
  50-case matrix compares independent reference and candidate executions.

## Surviving alternatives and unobserved boundaries

The probes do not establish a mapped above-4-GiB command-line producer, TDX/SEV
I/O overrides, the compressed video leg, recognized EFI handover, error-text
output, later decompression messages, or payload option-family registration.
Those remain open rather than being inferred from the serial prefix.

Two-UART probe payload timeouts are an artifact of the downstream payload and
are not compared. Single-UART default debug and quiet controls both exit 99
with the completion marker. Repeated/invalid console forms still expose the
known payload console gate and are not claimed as boot-parity controls.

The Cargo host-test attempt and the initial incorrect test expectations are
retained as failed attempts. Adversarial review also found that the first
compressed reader used a 64-KiB offset from the pointer instead of the pinned
segment-relative `cptr` bound; the corrected reader and unaligned regression
are included, and pre-boundary workspace/Q35 attempts are retained separately.
The pre-boundary live Q35 job predates that fix and is not final input identity.
Its 20/20 result and PIT retries are preserved in `q35-pre-boundary-*`; it is
not the corrected-image gate. Corrected Q35 job `9d79fe3275d4` passed 20/20
DIFF-PASS checks with all eight boots on attempt 1; its raw result is preserved
in `q35-logs.tar.gz` and `q35-summary.txt`.
