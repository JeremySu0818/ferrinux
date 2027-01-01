# Mixed console-entry candidate — 2027-01-01

Job `e89f9bd3db2b` exited `0` on live HEAD `fff6ee82…`.  The build log, xtask
record, verified image metadata, and exact staged patch are preserved here.

- Image: `e1811d581dc8f81a41d96bf75b5e806f2de10a0296fb870d0f6061859f846cd3`.
- Staged patch SHA256: `ccbc390d6bc66cde31e676c793cfcbd18210dff66b65a6b3980a6e9a97d2d276`.
- `xtask verify` passed; see `verify.log`.

Both mixed orders now reach orderly shutdown:

- `console=00:03:9.9 console=ttyS0 panic=-1`
- `console=ttyS0 console=00:03:9.9 panic=-1`

Their console-enabled, serial-report, and init-completion records match the
reference after timestamp normalization.  The main
`console=00:03:0.0 panic=-1` case also still passes with the association,
report, and enable records.  The earlier `f11b … 1110` failures are retained in
`controls/rust-mixed-*-before.log`.

A final formatting-only edit and the full debug/release/Q35 gates remain.
