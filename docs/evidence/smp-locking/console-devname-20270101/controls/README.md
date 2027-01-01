# Reference devname controls — 2027-01-01

These paired-control inputs use the same QEMU 11.1.4/Q35/four-CPU/initramfs
conditions as the main probe.

- `reference-options.log`: `console=00:03:0.0,115200 panic=-1` reaches orderly
  shutdown and emits the association with `"00:03:0.0"` (the options are not
  part of the devname), followed by the report and `ttyS0` enable.
- `reference-nomatch.log`: `console=00:03:9.9 panic=-1` produces no kernel
  console stream and no init completion marker on serial. QEMU exits `99`, so
  the generic runner labels it `AMBIGUOUS` rather than `RAN-TO-END`; this is a
  no-console control, not a successful boot comparison.

The final Rust image must be run with the same two inputs and compared by raw
exit/log shape and by the association/report/enable records where present.

The earlier single-family gate also rejected both mixed orders
(`00:03:9.9 console=ttyS0` and `ttyS0 console=00:03:9.9`) at `f11b … 1110`.
The reference completes both; the preserved `rust-mixed-*-before.log` files show
that failure.  The generalized supported-entry check is being verified separately.

The no-match screen-clear tail difference is also visible in earlier default
candidate captures, so it is not attributed to the devname implementation or
used as evidence of whole-image parity.  It remains a separate early BIOS/VGA
comparison boundary.
