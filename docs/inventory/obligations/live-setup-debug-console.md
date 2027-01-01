# Setup-time `debug` early console — bounded milestone

Status: the default BIOS producer and exact boolean-token scan are implemented
for the tested Q35 path. The active `smp` obligation remains **recheck**; this
unit does not close full early-console, loglevel, or Rust-only real-mode
migration gates.

## Pinned behavior and implementation

`arch/x86/boot/main.c:140-143` calls `console_init()` and then prints
`early console in setup code\n` when `cmdline_find_option_bool("debug")` is
nonzero. `arch/x86/boot/cmdline.c:100-156` is a state machine, not a simple
whitespace tokenizer: a mismatch is consumed before the skip state, so short
malformed prefixes can suppress a following valid token. `arch/x86/boot/tty.c:28-65`
emits through BIOS teletype and maps LF to CR followed by LF; the default
`console=ttyS0` path has no early-serial base and therefore does not emit this
setup line on the guest serial chardev.

`rust/arch/x86/boot/setup.S` now performs that scan at the pinned setup position,
including the wrapper's NULL/inaccessible `-1` result and its `FS` side effect,
and emits through a register-preserving BIOS routine. The parser also preserves
the pinned callee-saved registers and `calll`/`retl` ABI; see
`docs/evidence/debug-early-console-final-20270101/review-hold.md`. The earlier
payload-side `serial_puts` approximation was removed: it incorrectly added a
serial record and ran after payload initialization.

## Evidence and remaining gates

The candidate image and build/verification records are in
`docs/evidence/debug-early-console-final-20270101/`. Matched `-nographic` and
`-serial file:` probes cover `debug quiet`, `quiet`, `debug=1 quiet`, ordering,
negative `debug=1`, and the short-prefix cases `d debug`, `de debug`, and
`debu debug`. The ABI-corrected targeted matrix matches all quiet/parser cases
after CRLF/LF normalization in both capture modes. Earlier pre-ABI captures
with reference-only `e\r`/escape fragments, unchanged-image repeats, and the
capture-configuration matrix are preserved as historical attempts. The full
Q35 retry job `bd62c8044fea` passed **20/20 DIFF-PASS** (`reg512` attempt 2 after
one PIT retry). Verbose `quiet debug`, `debug`, and `debug=1` logs remain
**DIFF-FAIL** for the pre-existing kernel log model, although their setup-line
presence and position match.

The setup-stage early-serial increment now implements valued-option parsing,
UART initialization/transmission, and the scanner read-before-increment fix.
Bounded probes match exact setup-line bytes and UART trace prefixes for
`earlyprintk` and `console=uart8250`/`uart`; see
`docs/evidence/early-serial-setup-20270101/`. The compressed serial leg is
tracked separately in `live-compressed-early-serial.md`; the payload
option-family console gate and complete verbose debug/loglevel parity remain
open. Stage-by-stage research is recorded in
`docs/design/early-serial-console.md`. Earlier raw attempts, input identities,
and verification limits remain in
`docs/evidence/debug-early-console-final-20270101/README.md`.
