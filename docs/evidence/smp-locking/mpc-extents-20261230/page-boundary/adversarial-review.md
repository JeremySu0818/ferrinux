# Adversarial review — physical page boundary

A wrong implementation that assumes the MPC extent is confined to one page could
pass the original low-address fixture but fail this relocated input.  The probe
therefore verifies the actual page crossing (`0xf6ff0` through `0xf70bf`) and
reads back every table/MPF byte before continuing.  Both kernels parse the same
bytes and reach the same topology and completion observations.

The first attempt was rejected by the probe's own incorrect reservation guard;
it produced no kernel observation and is not used as evidence.  The corrected
probe checks the BIOS reserve cover and verifies the relocation explicitly.

This does not establish non-Q35 mappings, out-of-range physical addresses,
out-of-bounds C behavior, or general mapping parity.  Those remain open along
with the other SMP gates.
