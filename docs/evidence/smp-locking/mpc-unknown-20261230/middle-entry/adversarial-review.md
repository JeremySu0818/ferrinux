# Adversarial review — offset-88 unknown MPC entry

The claim is limited to dump-and-stop behavior when an unknown entry precedes
later table entries, plus the resulting no-explicit-IRQ fallback and boot
completion.  The injection verifies offset 88 and preserves the complete table,
so a final-entry-only test cannot satisfy it accidentally.

An implementation that continues walking after the unknown type would apply the
later interrupt-source and lint entries and would not produce the reference's
`BIOS bug, no explicit IRQ entries, using default mptable` transition.  The
reference and Rust instead both stop at `type ff`, emit the same 13 rows, take
that fallback, retain four present CPUs, and shut down.  The 14-line key
comparison checks those consumer-visible transitions rather than only the dump
or completion marker.

No production code changed, so this review adds no new unsafe invariant.  The
complete logs still contain unrelated timing and payload differences; malformed
extents, other unknown-entry positions, warning traces, physical maps,
hot-add/RCU/uevent, MSI/proc, and the remaining SMP gates stay open.
