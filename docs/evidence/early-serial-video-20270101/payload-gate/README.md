# Downstream payload `console=uart8250` gate — research only

Append: `console=uart8250,io,0x3f8,115200 debug quiet`.

The reference exits 99 after emitting `earlycon: uart8250 I/O:0x3f8` and
`printk: legacy bootconsole [uart8250] enabled`, then reaches the init completion
marker. The candidate times out after the setup and compressed extract-kernel
lines and never reaches init. The candidate nographic capture likewise contains
no payload panic or init record. These are downstream payload console-registration
results, not a failure of the bounded setup/compressed serial/video prefix.

The `console=uart,io,0x3f8,115200` alias shows the same downstream split:
reference reaches `earlycon: uart0` and init completion; candidate times out
after the compressed extract line. Both alias logs are retained as `.log.gz`.

Raw logs are retained as `.log.gz` files to preserve CRLF bytes.

Relevant producers for the next unit are `kernel/printk/printk.c:2626-2690`
(`console_setup`) and `drivers/tty/serial/8250/8250_core.c:466-517`
(`univ8250_console_match`), together with the payload's `mb25_console_announce`
census and registry assertions. The candidate gate remains open; no payload
fix is claimed here.
