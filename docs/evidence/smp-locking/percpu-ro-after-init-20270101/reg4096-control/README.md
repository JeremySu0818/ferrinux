# Focused 4096 MiB control — 2027-01-01

The initial full matrix job `f182c676fbdd` had one failure: `reg4096` timed out
after 180 seconds with QEMU exit `124`, only SeaBIOS output, and no kernel
banner or init completion marker. The complete failed attempt is preserved in
`../failed-matrix/`.

Two fresh controls used the same QEMU 11.1.4, q35/qemu64, 4096 MiB, four CPUs,
initramfs, and `console=ttyS0 panic=-1` conditions:

- Rust image `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`:
  `rust-reg4096-20270101T043740Z.log`, orderly shutdown and completion marker.
- Pinned reference `defconfig-20261217T021654Z` bzImage:
  `reference-reg4096-20270101T043743Z.log`, orderly shutdown and completion
  marker.

`compare-reference-rust.txt` and `compare-fresh-reference.txt` both report
`DIFF-PASS` against `tests/golden/reference-m4096-boot.log`. These focused
controls investigate the timeout; they do not replace or erase the failed full
matrix attempt, and a full-matrix rerun is still required. The earlier preserved
offset-array matrix had the same pre-kernel timeout class at `reg512` before its
rerun passed; that history is a lead, not proof that this candidate is unaffected.
