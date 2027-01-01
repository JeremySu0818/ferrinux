# Console and UART review, 2027-01-01

The review covers the 38 original local commits after 6781bc0a and through
0f095a4e, with the source pinned at d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5.
The six audit groups cover 2,577 paths. The pass over each commit classified
source, test, documentation and evidence changes including intermediate
revisions. It found 555 Rust hunks and checked gzip decoding for 162 inputs
and JSON parsing for 75 evidence files. Two compressed suite logs contain
failures. Historical attempts are kept alongside the corresponding fixes.
These are inventory checks. Semantic checks below target operations and their
callers and do not certify every path, configuration or evidence line.

| Original commits | Review focus |
| --- | --- |
| e82e0a4f d1ca390b 6fe11eb2 7f2e2a62 | GP entry, user opcode windows, register dumps, boot loglevel and retained comparisons |
| ea36f73a afe98f75 6dbb549a b8de1097 83558ec2 4bab01ff | krealloc ownership, pending cleanup, pool, command line and setup records |
| 4a38879c 2e642b15 9fa67dd1 6956392e 233ae9cb a3e02d0f | Shared lock and unwind, pending writer, pageblock and list ownership. See ../sheaf-lock-review-20270101/ |
| 18056ed1 89fdbba3 705267af 87f710d9 08769cd4 266ce705 77f818b2 47050302 | Setup, compressed serial/video, printk, ttyS, devname, null and command-line capacity |
| 046cc991 f2a9a103 fff6ee82 4e8bb97c 400e8e7a fbdd8c7e 6a81cfb4 ced46eb1 | First chunk, dynamic storage, AP IDs, preemption, offsets and read-only layout |
| a497df96 906ab611 6a6b8ebd 7a186729 1de8cfb5 0f095a4e | Follow-up records and socket probes. Recompared saved priority, CMSG and receive-priority transcripts. Timeout output matches after removing interleaved printk, with three negative-timeout warnings on each side |

## Source checks

* kernel/printk/printk.c lines 2561–2689, init/main.c lines 627–656
  and lib/kstrtox.c lines 60–116. Bound the parser copy independently of
  the stored name. Keep options borrowed from the reserved static command
  line through serial registration. Test absence vs empty, options past
  the copy, lifetime, duplicate ownership, sign, overflow and narrowing.
* printk.c lines 2951–2995, 3126–3151, 3232–3308 and 3966–4230.
  The old global minimum delayed readers that were ahead. Walk one record
  per reader per round. Preserve loss through suppression, consume it on
  the next write, and initialize readers from the registered console.
  Distinguish the earlycon handoff from a first registration with replay.
  Capacity exhaustion in the fixed registry must precede driver callbacks.
* arch/x86/boot/early_serial_console.c lines 117–149 and
  drivers/tty/serial/{earlycon.c,8250/8250_early.c}. Convert baud before
  the zero check, parse optional clock syntax and warn with the original
  field before port access. Use unsigned 32-bit divisor arithmetic.
  If multiplying by 16 wraps to zero, stop with InvalidOption before DLAB
  after four writes. A C division by zero has no defined result. This
  choice does not reproduce a hardware divide exception.

## Reproduction and limitations

Job JSON files preserve commands, input revisions and outcomes. The two
intermediate archives retain earlier builds, comparisons and probes.
The long devname followed by ttyS0 timed out before the fix (50b404ebbaa3).
Both ttyS0 and ttyS65536 already booted because the driver can map an
out-of-range index back to zero. The registry test distinguishes the two
paths before the driver acts. On the second image, separate earlycon and
default ttyS0 hit lifecycle check 1111 (632a4ea535f8) after both consoles
printed the handoff. On the corrected image, all seven clock probe records
(earlycon configuration, boot enable, two ttyS enables, two boot disables
and init completion) match the reference after stripping timestamps.

The existing no_std unwind diagnostic on kernel-x86-64 host Clippy and five
pre-existing formatting hunks persist. The before and result diagnostics
match. The four-entry registered list, non-COM1 readback, general MMIO,
parallel printing, and full Linux memory geometry remain separate obligations.

The final matrix image b9ca3d2f9a31386a84ee6c0f44042da4deca15c3cf1919e2bfb4888660324b73
passed build, verify, Q35 20/20 on first attempts and all four probes.
The intermediate handoff build bbb5bdd9 also passed the clock case.
The workspace passed 2,675 tests. The focused debug and optimized suites
each passed 135, and compressed host tests passed nine at each of O0 and O3.
