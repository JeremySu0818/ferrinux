# Passed focused regular 512 MiB reproduction

- Job state: `passed`; launcher exit `0`, runner verdict `RAN-TO-END
  (isa-debug-exit)`, QEMU exit `99`.
- Tested image: `/tmp/opencode/root-window-decoder-image-1e3cf2d5.bin`, SHA-256
  `1e3cf2d58b63520149276275deeb8b17821c49afff4368b5eaf0280fa43c3f29`;
  `dist/ferrinux-mb1-x86_64.bin` has the same hash. The uncompressed payload
  hash is `73f1e8c3a04aea5afcb5af8e1859a1009beb89a07b10c65992130d3b331367a0`.
- Source identity: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`; 38 staged
  Rust/tool/test entries, raw snapshot SHA-256
  `170ec141baf71d364a0e4ea604521f875b0d21f6a9f1e935ab8c28e354878b15`.
  The current staged source index is byte-identical and there are no unstaged
  changes under `rust`, `tools`, or `tests`.
- Conditions: q35, `qemu64`, 512 MiB, 4 CPUs, regular command line
  `console=ttyS0 panic=-1`, with the shared pinned initramfs.
- Raw serial evidence: `reg512.log` (SHA-256
  `aa686526c63772a617fb7130490cbc420b439035ecf19da2ec7b02d560aadf9b`).
  It contains the Linux banner, command line, all nine E820 entries and gaps,
  and `FERRINUX-INIT: done, requesting orderly shutdown` at line 390. No
  `FERRINUX-PANIC-MODEL` line is present. `reg512.meta` records QEMU `99`;
  its SHA-256 is `615b43d3f58ddc498d712dec2ca15d4261506b91bc48de54b30de93102396cc1`.
- `cmp-reg-512.txt` is `DIFF-PASS`: conditions, command line, all E820 entries
  and gaps, protocol formatting, zero-timestamp subset, banner, RAM-map header,
  and record order all match the pinned 512 MiB golden.
- This establishes that the earlier `reg512` timeout was not a deterministic
  producer mismatch. The complete 20-check matrix must still be rerun on the
  same immutable image; this focused result alone does not close that gate.

The receipt, raw log, metadata, source identity, image hash, and comparison were
inspected before acknowledgement. Preserve this image for the matrix rerun.
