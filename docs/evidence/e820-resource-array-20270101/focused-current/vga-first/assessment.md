# Failed `vga+` payload boot job 62ea7e89a50b

- Job state: `failed`; launcher exit `3` (harness timeout), QEMU exit `124`
  after 180 seconds. This is not a passing boot gate.
- Tested image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256
  `fb6db493fcf67e164d6b6bd72a43d40c48937e8da0457797b53b7e5cc8eaeeef`.
  The build record and current file match. The uncompressed payload hash
  `3cb214162ba136a775291fcdb9ff60cc3dbd756671c12ddb0803d719b09d64e0`
  also matches `build/payload.bin`.
- Conditions: q35, `qemu64`, 4096 MiB, 4 CPUs, regular command line
  `console=ttyS0 panic=-1`, with the shared pinned initramfs.
- Source identity at inspection: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`;
  36 staged Rust/tool/test entries in `source-index.txt`, SHA-256
  `dea913590efd9c24ee9290cb98bddec9ebe3e691e28fb38b59dd4e2b6a0b88b5`;
  no unstaged changes under `rust`, `tools`, or `tests`.
- Raw serial evidence: `reg4096.log` (SHA-256
  `5476a1f4649c5b07648bb9d69c94b146fb194ae7d1e3b6057f69d704822ab4d1`).
  The `vga+` correction gets through PCI enumeration, interrupt links, VGA
  arbitration, HPET, and the PNP0C01 claim. Line 263 then reports
  `FERRINUX-PANIC-MODEL: pnp resource window out of model`; the required
  `FERRINUX-INIT: done, requesting orderly shutdown` marker is absent.
  `reg4096.meta` records QEMU `124` and the 180-second timeout.
- The next diagnostic must inspect the live PNP resource children, flags,
  events, and model names. A separate source comparison found that the Rust
  BAR decoder drops low flag bits preserved by pinned `decode_bar`; an isolated
  producer/expectation patch passes all 54 PCI host tests, but it is not yet
  applied to the live snapshot.

The failed job was inspected before acknowledgement. Run the prepared PNP-tree
probe on this immutable image before applying the producer and bounded PNP
endstate corrections.
