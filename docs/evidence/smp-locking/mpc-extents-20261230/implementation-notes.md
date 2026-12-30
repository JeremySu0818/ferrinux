# Mapped final-entry implementation notes

The live helper first parses the declared extent with the unchanged strict
parser.  `has_truncated_entry` only advances the decoder iterator; it invokes no
architecture callback and therefore cannot duplicate processor, bus, IO-APIC,
or IRQ registration.

If that preflight finds a truncated known entry, the helper maps
`declared_length + MPC_MAX_ENTRY_LEN` bytes.  The largest entry is 20 bytes, so
this covers any final entry whose type byte lies inside the declared extent.
`parse_c_mapped` keeps the declared length for checksum and loop termination,
but bounds each complete entry read by the supplied mapped slice.  The late
callback receives the declared slice for hex dumps, not the larger mapping.

Unknown entry types do not trigger the fallback: the preflight stops at the
unknown entry and the existing dump path handles it.  If the supplied mapped
slice is insufficient, the iterator returns `TruncatedEntry`; it never reads
past that slice.  Physical page-boundary behavior and all non-Q35 mappings remain
verification items, not assumed parity.
