# Adversarial review — firmware-derived initial descriptors

The claim is limited to replacing the Q35-only descriptor count/order assertion
with live state validation, and to the matching `pc` MPS/APIC prefix.  It is not
a claim of complete non-Q35 boot parity.

The old implementation rejected the valid six-descriptor `pc` list because it
required seven Q35 descriptors including `MCFG`.  The new check derives count,
index targets, signatures, DSDT revision, and flags from the installed list and
its live header.  Host regressions accept both firmware shapes and reject bad
DSDT indices, revisions, and flags, so simply disabling the gate is not the
implemented behavior.

The corrected `pc` run reaches the same 18 selected observations through
symmetric I/O setup as the reference.  Its next transition is instead
`device-probe window out of model`; the reference continues to orderly shutdown.
That later failure remains an explicit blocker and is not hidden by the
matching prefix.  The normal Q35 matrix passes 20/20 on image `12db72b5…`.

Build `d906a9e7e2a6`, workspace `06474b72b636` (2,248 tests), target Clippy, and
image verification are preserved.  Full warning traces, the type-2 raw NULL
dereference, other firmware shapes, hot-add/RCU/uevent, MSI/proc, and the other
SMP gates remain open.
