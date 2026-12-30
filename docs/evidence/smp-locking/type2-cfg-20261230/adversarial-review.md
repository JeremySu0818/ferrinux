# Adversarial review — type-2 IRQ cfg

## Claim and counterexample

The candidate's claim is limited to reading IRQ0's vector-domain cfg through
the existing live descriptor/parent state and failing explicitly when that
cfg was not allocated.  The distinguishing input is MPF `feature1=2`, which
skips IRQ0 in the pinned default constructor.

Wrong implementations considered:

- Deriving `isa_irq_vector(0)` unconditionally: this was the old Rust behavior
  and hid the missing cfg until `timer-no-pin`.
- Checking `pin1` before reading cfg: this changes the pinned failure order and
  still misses the NULL `irqd_cfg` condition.
- Reading the MP child's fields as though they were `irq_cfg`: the child and
  vector parent are distinct; the candidate reads `F7B_APICD.hw_cfg_vector`.
- Allocating a synthetic cfg to make type 2 boot: this would diverge from the
  pinned NULL-state behavior and is rejected.
- Emulating the C NULL dereference or inventing its registers/warning stack:
  rejected; the existing explicit model-failure boundary is retained.

## Evidence and limits

The pinned disassembly and raw log establish the earlier `cfg->vector` read.
The pre-fix and final Rust probes, the normal control, host APIC/MPS tests,
target Clippy, completed workspace job `1a852f258300`, and completed matrix job
`3015029dbb86` are separate evidence classes.  A matching Rust sentinel is not proof of external parity: the pinned
reference still ends in its raw kernel NULL dereference.  That mismatch, other
malformed MPC cases, and the remaining SMP gates stay open.
