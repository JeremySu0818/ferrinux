# Failed corrected traversal payload boot job 81a1bd6a19df

- Job state: `failed`; launcher exit `3` (harness timeout), QEMU exit `124`
  after 180 seconds. This is not a passing boot gate.
- Tested image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256
  `7f25c924372c39cc8767d63412734623fb891269c01baa0ccf6ae581f7de64da`.
  The build record and current file match. The uncompressed payload hash
  `3b2cefba1f62bc00b23dd18a13ee70df3fb23808cd81ce01a667d47e322545a7`
  also matches `build/payload.bin`.
- Conditions: q35, `qemu64`, 4096 MiB, 4 CPUs, regular command line
  `console=ttyS0 panic=-1`, with the shared pinned initramfs.
- Source identity at inspection: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`;
  36 staged Rust/tool/test entries in `source-index.txt`, SHA-256
  `b4947793a5f894848a30c4ef53d17560fd7aabdce8392e7b2476022d73082706`;
  no unstaged changes under `rust`, `tools`, or `tests`.
- Raw serial evidence: `reg4096.log` (SHA-256
  `07abf0e3b3eb5daba2fb01cba1623d4aae53a19dae08b824ffcf014917061475`).
  The candidate matches the pinned 4096 reference PCI message prefix through
  the complete six-device scan, then line 218 reports
  `FERRINUX-PANIC-MODEL: pci-enumeration window out of model`. The required
  `FERRINUX-INIT: done, requesting orderly shutdown` marker is absent;
  `reg4096.meta` records QEMU `124` and the 180-second timeout.
- The earlier pre-scan census failure is fixed in this image, but a later
  PCI object/resource-tree endstate failure remains open. The isolated
  linked-window host survey passes, so the live earlier-E820/tree state and
  exact failing predicate must be inspected rather than inferred.

The failed job was inspected before acknowledgement. A read-only GDB probe of
this immutable image is the next diagnostic; no focused or matrix boot is
claimed.
