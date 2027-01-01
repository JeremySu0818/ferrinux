# Passed full matrix rerun for the level-6 census image

- Job: `80c83489dcc9`; launcher state `passed`, exit `0`. The raw job log
  records `MATRIX e820-resource-array-level6-census-retry-20270101 pass=20
  fail=0 (of 20)`.
- Tested image: `/tmp/opencode/root-window-decoder-image-1e3cf2d5.bin`, SHA-256
  `1e3cf2d58b63520149276275deeb8b17821c49afff4368b5eaf0280fa43c3f29`.
  `dist/ferrinux-mb1-x86_64.bin` has the same hash. The uncompressed payload
  SHA-256 is `73f1e8c3a04aea5afcb5af8e1859a1009beb89a07b10c65992130d3b331367a0`.
- Source identity: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`; 38 staged
  Rust/tool/test file/object entries, raw snapshot SHA-256
  `170ec141baf71d364a0e4ea604521f875b0d21f6a9f1e935ab8c28e354878b15`.
  `source-index.txt` is byte-identical to the current staged source index, and
  there are no unstaged changes under `rust`, `tools`, or `tests`.
- Conditions: QEMU 11.1.4, q35/`qemu64`, four CPUs, the shared pinned
  initramfs, and the regular or `ferrinux.meminfo` command line at 256, 512,
  2048, and 4096 MiB. Every metadata sidecar records QEMU exit `99` and the
  expected image hash.
- All 20 `cmp-*.txt` files were inspected and are `DIFF-PASS`; none contains a
  hard-check failure. The four regular comparisons cover conditions, command
  line, E820 entries/gaps, and the byte-exact protocol subset. The sixteen flag
  comparisons cover meminfo, zonemap, RCU/device windows, and command-line/log
  buffer checks.
- `attempts.txt` records one attempt for each of the eight boots, all
  `final=reached-model`; every attempt runner ends `RAN-TO-END`. Each raw log
  contains exactly one `FERRINUX-INIT: done, requesting orderly shutdown`
  sentinel and no `FERRINUX-PANIC-MODEL` line. The original runner logs and
  metadata sidecars were also hash-checked against the preserved copies.
- This rerun supersedes the transient `reg512` timeout in matrix
  `acd452d017f2`, whose failed evidence remains in
  `matrix-level6-census-failed/`. The focused reproduction `62d82e6df6d3`
  also passed DIFF-PASS, but this full 20-check rerun is the matrix gate.

This establishes the recorded boot-matrix result for the immutable image and
source snapshot only. It does not close the independent NPROC reservation
geometry DIFF-FAIL, the unmodeled legacy IO producers, full SMP/RCU/scheduler
work, or the other subsystem obligations.
