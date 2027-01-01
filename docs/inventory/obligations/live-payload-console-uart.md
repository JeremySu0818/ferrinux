# Payload `console=uart8250` option family — open

Status: open. The bounded setup/compressed serial and video work does not claim
payload console registration parity. The active `smp` obligation remains
**recheck**.

## Pinned producers and current mismatch

`kernel/printk/printk.c:2625-2689` decodes each `console=` token into a
`console_cmdline` entry. For `console=uart8250,io,0x3f8,115200`, the entry is
name `uart8250`, index 0, with options `io,0x3f8,115200`. The earlycon match in
`drivers/tty/serial/8250/8250_core.c:466-517` accepts the `uart` prefix, parses
the I/O type and address, finds the corresponding `serial8250` port, and runs
`serial8250_console_setup`.

The current payload census in `mb25_console_announce` accepts only one
option-free `ttyS` token and fails loud on other families. The printk fixture
parser also rejects the earlycon name/options shape instead of producing the
match and setup operations. A read-only differential on the current image
reference reaches earlycon and orderly shutdown; the candidate stops after the
compressed extract line and never reaches init. The `uart` alias has the same
result: reference exits 99 with `earlycon: uart0` and init completion; candidate
times out after the extract line. Raw logs are in
`docs/evidence/early-serial-video-20270101/payload-gate/`, including the `uart`
alias control.

## Required next implementation and verification

Implement the real token census and registry entries, the earlycon name/options
decode, `univ8250_console_match` port selection and setup, and the corresponding
serial8250 registration and failure paths. Preserve repeated-console ordering,
invalid-option errors, and the default `console=ttyS0` control. Verify
`uart` and `uart8250` with `io`, `mmio`, `mmio16`, and `mmio32` forms as
applicable, plus malformed addresses/options and repeated tokens through live
payload callers. Do not synthesize a console registration or weaken the existing
census and registry gates.
