# Passed regular boot for the level-6 census image

- Job state: `passed`; launcher exit `0`, runner verdict `RAN-TO-END
  (isa-debug-exit)`, QEMU exit `99`.
- Tested image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256
  `1e3cf2d58b63520149276275deeb8b17821c49afff4368b5eaf0280fa43c3f29`.
  The metadata and current file match. The uncompressed payload hash
  `73f1e8c3a04aea5afcb5af8e1859a1009beb89a07b10c65992130d3b331367a0`
  matches `build/payload.bin` and the build record. An immutable copy is
  `/tmp/opencode/root-window-decoder-image-1e3cf2d5.bin`.
- Tested ELF: SHA-256 `e0342132d21e61949a9dabaf9989ea916350e25f305137f1c9eba9a0167ff8fa`.
- Conditions: q35, `qemu64`, 4096 MiB, 4 CPUs, regular command line
  `console=ttyS0 panic=-1`, with the shared pinned initramfs.
- Source identity at inspection: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`;
  38 staged Rust/tool/test entries in `source-index.txt`, SHA-256
  `170ec141baf71d364a0e4ea604521f875b0d21f6a9f1e935ab8c28e354878b15`;
  the current staged source index is byte-identical and there are no unstaged
  changes under `rust`, `tools`, or `tests`.
- Raw serial evidence: `reg4096.log` (SHA-256
  `c07a5c7c6c774ef47ee934ee5ce70eda00c1cb2b973eb1bc6fefcffad0a5e96b`).
  It contains the `00:03: ttyS0 ... is a 16550A` probe, the NVRAM and
  `drm_connector` lines, and `FERRINUX-INIT: done, requesting orderly shutdown`
  at line 399. No `FERRINUX-PANIC-MODEL` line is present.
  `reg4096.meta` records QEMU `99`; its SHA-256 is
  `2afb2502c244a8f71f7610e4c8462ed523e953ff3809c606ab860d0214b771d8`.
- This establishes the regular 4096 MiB boot only. The full 20-check matrix
  over regular and `ferrinux.meminfo` boots at 256/512/2048/4096 MiB remains a
  separate required gate and has not been run or claimed.

The receipt, raw log, metadata, source identity, and image hash were inspected
before acknowledgement. Preserve this image for the full matrix.
