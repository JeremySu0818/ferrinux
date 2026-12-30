# Default MPS type 2 and IRQ cfg — 2026-12-30

Status: partial unit committed as `ae87268d`.  The pinned reference's raw NULL
dereference remains open and is not claimed to be reproduced or closed.

## Source-derived mismatch

The type-2 default constructor skips IRQ0 and IRQ13.  In the pinned
`setup_IO_APIC_irqs`, pin 0 therefore has no `pin_2_irq` allocation.  The legacy
IRQ0 descriptor has no vector-domain `apic_chip_data`, so
`irqd_cfg(irq_get_irq_data(0))` returns NULL.  `check_timer` subsequently reads
`cfg->vector` while preparing the `..TIMER` print.

The pinned disassembly at `setup_IO_APIC+0x26b` is `mov 0x4(%r15),%esi` with
`r15 == 0`; the preceding instructions call `irq_get_irq_data(0)` and
`irqd_cfg`.  The raw reference log reaches `Kernel panic - not syncing` before
`..TIMER`.  The earlier Rust payload instead derived `isa_irq_vector(0)` and
stopped later at `timer-no-pin`.

`reference/` preserves the pinned log/probe and disassembly.  `before/`
preserves the current pre-cfg-change Rust probe on image `12c7a6de…`.

## Candidate operation

The candidate adds a live cfg-vector read through the existing descriptor and
vector-parent state.  It uses `F7B_APICD[0].hw_cfg_vector` when the pin
allocation installed the parent/child state, and raises an explicit
`timer-no-cfg` model failure when that state is absent.  It does not invent a
C register dump, warning stack, RCU completion, or topology state.  The normal
IO-APIC path and matrix cross-check remain in place.

Initial candidate build `4b3fd6a88032` produced image `2844d90f…`; its logs
are retained as superseded evidence.  Final build `db7dea67c99a` produced image
`abc3e4a8264ccdb492fc29f22f06146da06f0ea5e2f7eb1f29b69b4f37b208fd` and passed
`xtask verify`.  The final type-2 probe stops at the explicit `timer-no-cfg`
model failure before `..TIMER`; the final normal control still prints
`..TIMER: vector=0x30` and reaches orderly shutdown.  `after-final/`,
`normal-control-final/`, and `type2-compare-final.txt` preserve those results.
The pinned reference still has its raw NULL dereference, so the external
type-2 mismatch remains open.  Fresh workspace job `1a852f258300` passed 2,244
tests and matrix job `3015029dbb86` passed 20/20; local commit `ae87268d`
records the partial unit.  No type-2 parity or fallback-completion claim is made.
