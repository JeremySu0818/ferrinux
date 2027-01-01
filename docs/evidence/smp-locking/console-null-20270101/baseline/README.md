# Null/empty console baseline — 2027-01-01

The pinned defconfig has `CONFIG_NULL_TTY` unset.  With
`console=null panic=-1` and `console= panic=-1`, the reference records the
`ttynull` preferred-console entry but registers no console.  QEMU exits `99`
without the init completion marker on serial; the generic runner therefore
reports `AMBIGUOUS`, not a successful serial boot comparison.

The pre-change Rust image `be7f8661…` timed out instead.  These raw logs are
baseline failure evidence, not a passing differential.  The candidate implements
the same registry/no-console path without inventing a ttynull driver.
