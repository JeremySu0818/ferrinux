# Adversarial review — mapped final MPC entries

The candidate's limited claim is that a side-effect-free strict preflight can
select a C-mapped fallback only for a truncated known entry, while preserving
strict behavior and unknown-entry dumps.

Wrong implementations considered:

- Always using C-mapped iteration: this would change strict error behavior and
  is unnecessary for entry-aligned tables.
- Retrying after the late walk starts: earlier callbacks could already have
  registered state, causing duplicates; the preflight therefore runs before
  any callback.
- Mapping a whole page or reading beyond the supplied slice: this can invent
  initialized bytes and violates the safe boundary; the fallback maps only
  `declared_length + MPC_MAX_ENTRY_LEN` and checks every read.
- Treating an unknown type as truncation: this would suppress the pinned dump;
  the preflight stops at unknown entries and leaves them to the existing path.
- Passing the larger mapping to the late hex dump: this would print unrelated
  bytes; the callback receives the declared slice.
- Converting a truncated entry into success without reading it: this would hide
  the malformed input and diverge from the pinned complete-entry read.

Evidence includes debug/release host regressions, the 40-byte control, six
reference/candidate extent comparisons, the normal control, target lint, and
completed workspace job `35d5fddea457` and matrix job `56ce9e17e48c`.  Lengths below eight, bad checksum,
bad specification, null LAPIC, physical page boundaries, and non-Q35 mappings
remain unobserved or open; no general malformed-MPC parity claim is made.
