# Passed full matrix for the late E820 attachment guard image

- Job: `d3f7a0d86261`; launcher state `passed`, exit `0`. The raw job log
  records `MATRIX e820-resource-array-late-guard-20270102 pass=20 fail=0
  (of 20)`.
- Tested image: `/tmp/opencode/root-window-decoder-image-513c841e.bin`, SHA-256
  `513c841e0f2a82635c1d152c3f6a0929fbf17b9e596e5e84e7f54e66df1c721d`.
  `dist/ferrinux-mb1-x86_64.bin` has the same hash. The uncompressed payload
  SHA-256 is `cb4735228d5b7ee77798c573b1fe8b10cfdd8da464b2abbfd3e2f90f11d6434f`.
- Source identity: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`; 38 staged
  Rust/tool/test entries, raw snapshot SHA-256
  `f4879a12da1faf9199c97c8a9a504600d9bb6ce75c123745522f44ef93c55cb7`.
  `source-index.txt` is byte-identical to the current staged source index, and
  there are no unstaged changes under `rust`, `tools`, or `tests`.
- Conditions: QEMU 11.1.4, q35/`qemu64`, four CPUs, the shared pinned
  initramfs, and regular or `ferrinux.meminfo` command lines at 256, 512, 2048,
  and 4096 MiB. Every metadata sidecar records QEMU exit `99` and the expected
  image hash.
- All 20 `cmp-*.txt` files were inspected and are `DIFF-PASS`; none contains a
  hard-check failure. The regular comparisons cover conditions, command line,
  E820 entries/gaps, and the byte-exact protocol subset. The flag comparisons
  cover meminfo, zonemap, RCU/device windows, and command-line/log-buffer
  checks.
- `attempts.txt` records one attempt for each of the eight boots, all
  `final=reached-model`; every attempt runner ends `RAN-TO-END`. Each raw log
  contains exactly one `FERRINUX-INIT: done, requesting orderly shutdown`
  sentinel and no `FERRINUX-PANIC-MODEL` line. Original runner logs and
  metadata sidecars were hash-checked against the preserved copies.

This is the full 20-check matrix result for the immutable late-guard image and
source snapshot. It does not close the independent NPROC reservation geometry
DIFF-FAIL, unmodeled legacy IO producers, full SMP/RCU/scheduler work, or the
other subsystem obligations.
