# Payload `console=uart8250` / `console=uart` option family — partial

Status: **partially implemented; full family remains open**. The bounded setup/compressed
serial and video work still does not claim complete payload console or decompression
parity. The active `smp` obligation remains **recheck**.

## Pinned producers and decoded state

`kernel/printk/printk.c:2625-2689` decodes every `console=` token in command-line order.
The first comma separates the options pointer. In particular:

- `console=uart8250,io,0x3f8,115200` produces name `uart`, index `8250`, and options
  `io,0x3f8,115200` (not name `uart8250`, index 0).
- `console=uart,io,0x3f8,115200` produces name `uart`, index `0`, with the same options.
- A present but empty option string is distinct from a NULL options pointer.
- Repeated entries retain their original options on duplicate name/index; the last
  preferred entry determines `preferred_console`.

The early-param alias in `drivers/tty/serial/earlycon.c:176-265` also registers a real
`CON_BOOT` earlycon before the later `debug`/`quiet` tokens take effect. Its console
name/index comes from the match ID: `uart8250` becomes `uart` + `8250`, while `uart`
becomes `uart` + `0`. The later `univ8250_console_match`
(`drivers/tty/serial/8250/8250_core.c:484-517`) parses the options, selects an existing
`serial8250_ports` entry by iotype/address, binds it, and runs
`serial8250_console_setup(..., probe=true)` only when the remaining options pointer is
NULL. A successful real-console handoff clears `CON_PRINTBUFFER`, starts the real reader
at `prb_next_seq`, emits enabled/disabled events on both consoles, and unregisters the
bootconsole.

## Implemented production paths

- `rust/kernel/printk/src/console.rs`: ordered decode, option-presence tracking,
  bootconsole registration, preferred matching, bootconsole handoff, and match-fault
  propagation. `rust/kernel/printk/src/lib.rs` adds independent multi-reader ring flushing;
  inactive readers do not consume records.
- `rust/drivers/tty/src/earlycon.rs`: pinned earlycon integer/address decoding, mapbase
  versus membase state, mapping/setup/write operations, MMIO widths/register shifts, and
  invalid-clock state. `serial8250_core.rs` implements real port selection and setup;
  `serial8250_port.rs` implements live divisor probing and bounded transmit waits.
- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`: real `NextArg` census, early alias
  registration, deferred registry events, earlycon/real writers, selected-port output,
  init fd 1/2 routing, and level-6 re-registration through `register_console(port->cons)`.
  The earlycon MMIO mapping uses the compressed stub's existing flat 64-GiB identity map;
  it does not invent an allocation or registration.
- A missing options pointer is propagated as a distinct match fault to the payload's
  fail-loud halt. This models the pinned NULL-dereference path as a model failure; it is
  not a claim of C error equivalence. Present-empty and ordinary malformed options remain
  ordinary non-matches.

## Verification and remaining boundaries

The final2 candidate image is `a74f50b40ed46d34b8573e3a24335fb2e96d6018e4dab708238dea3821e55d50`;
its build/verify completed. Earlier matched probes on the same implementation established:

- default `console=ttyS0 debug quiet` is byte-identical to the reference;
- `uart8250` and `uart` with `io,0x3f8,115200`, omitted options, present-empty options,
  valid/invalid clocks, parity/flow options, repeated tokens, and malformed types have
  matching payload windows from `Command line:` onward and matching init completion;
- malformed and unassigned-port controls match exit status and silent output;
- low MMIO `0x3f8` registers and hands off, while the tested other MMIO addresses retain
  the reference's silent timeout behavior;
- verbose handoff has the reference's two enabled and two disabled event lines in order.

Final2 debug job `cd9ecbbc639e` and release job `892155ddec6c` each exited 0 with
`matches_index: true`, 425 result targets and 2,644 passed tests. Q35 job `0b92a409b0e1`
passed 20/20 DIFF-PASS checks with all eight boots on attempt 1 and no retries. Raw research logs are under
`/tmp/opencode/payload-earlycon-*`; the committed evidence directory is
`docs/evidence/payload-earlycon-20270101/`.

## `ttyS` options follow-up

The payload also accepts general `ttyS` entries, including options and nonzero indices,
through the existing default-match/setup path. Candidate image
`1fba0850a899cc38692cf2b46ccb360ced530398c117c736f58ff46eda1a0573` has matched quiet
probes for `console=ttyS0,115200n8`, `console=ttyS0,9600`, and `console=ttyS1`; the
original default and earlycon controls remain matched. Debug job `fc2c080bff1b` and
release job `a49dd71c36dd` each passed 2,645 tests with `matches_index: true`. A host
regression drives `ttyS1,115200n8` through the full 8250 init chain. Q35 job `3670cf4643f7` passed 20/20 with all eight boots on attempt 1 and no retries;
the fresh final exercise passed 2,645 tests.

Still open: exact mapping behavior outside the existing identity map (including the
64-GiB boundary), MMIO cache-attribute parity, live non-COM1 hardware readback, full CTS
flow-control waits, later compressed decompression messages, ttynull and registry
capacity cases, and live SMP/differential gates. No full console, MMIO hardware, or rewrite
completion is claimed.

## Devname follow-up — partial implementation

The pinned `console=DEVNAME:ctrl.port` parser and serial-base association path are
implemented through `console_setup`, `serial_core_register_port`, and the existing
univ8250 re-registration caller.  The baseline paired probe is preserved in
`docs/evidence/smp-locking/console-devname-20270101/baseline/`: the reference emits
the association, report, and `ttyS0` enable records, while the pre-change image
timed out.  The PM-aware image `c669dc3f…` then passed the same live probe with
the association, report, and enable records in order; see `pm-candidate/`.
The fixed registry representation still rejects overlong identities/options
explicitly.  The generalized supported-entry check also covers mixed ttyS/devname
entries; image `e1811d58…` passed both mixed orders with matching selected records.
The definitive image `be7f8661…` passes debug and release workspace jobs
`b883a94344b8` and `60ba5fd404e7` with 2,663 tests each, and Q35 matrix job
`411b8a472dde` with 20/20 `DIFF-PASS` results and every boot on attempt 1; see
`definitive/`.  The null/empty follow-up records the `ttynull` preferred entry
without inventing a driver when `CONFIG_NULL_TTY` is off; image `e7fe4c4c…`
matches the reference’s QEMU `99`/no-serial-marker behavior for both forms.
The mixed `ttynull`/`ttyS` predicate now accepts both orders.  Image
`858d9106…` passes debug and release jobs `c9ca1eb4233b` and `61a42b1b0e6e`
with 2,664 tests each, and Q35 matrix job `b0570c41d625` with 20/20 `DIFF-PASS`
results and every boot on attempt 1; see `final-matrix/`.  The separate early
screen-clear tail boundary, registered-list capacity, exact MMIO behavior, and live SMP
remain open. Command-line capacity overflow/duplicate controls are verified on image
`a17cfc0b…` in `docs/evidence/smp-locking/console-capacity-20270101/`.

## Console review

The later [review](../../evidence/smp-locking/console-review-20270101/README.md)
supersedes the overlong identity and option restrictions above. The parser
truncates its name copy and borrows the option field. Reader order, loss and
the separate earlycon to ttyS0 handoff have regression coverage. A full
registered list now rejects before setup. Linux embeds the list node, so
the fixed four-entry limit remains open, along with concurrent printing
and exact hardware handling of undefined divisor inputs.
