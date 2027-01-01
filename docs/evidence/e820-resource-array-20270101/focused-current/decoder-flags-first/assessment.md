# Failed root-flag payload boot job f29d433c038d

- Job state: `failed`; launcher exit `3` (harness timeout), QEMU exit `124`
  after 180 seconds. This is not a passing boot or matrix gate.
- Tested image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256
  `adcc08d5e7693ffeac43d2684879e0a7d493a3106e5129cbd6d649088965b56d`.
  The metadata and current file match. The uncompressed payload hash
  `0ef66160ac131cfdecb172af460919a00377550c2764ca0d673696359f450716`
  matches `build/payload.bin` and the build record. An immutable copy is
  `/tmp/opencode/root-window-decoder-image-adcc08d5.bin`.
- Conditions: q35, `qemu64`, 4096 MiB, 4 CPUs, regular command line
  `console=ttyS0 panic=-1`, with the shared pinned initramfs.
- Source identity at inspection: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`;
  38 staged Rust/tool/test entries in `source-index.txt`, SHA-256
  `00a160c4d9e9821034a71136a4a004b1fb721d00df41763f624eb1d1995abcd5`;
  the current staged source index is byte-identical and there are no unstaged
  changes under `rust`, `tools`, or `tests`.
- Raw serial evidence: `reg4096.log` (SHA-256
  `e35f8f26a539dfec008db3160fb20dfcb0a257057a10f456a6c27bf07737f22f`).
  Lines 191-198 contain the PCI host-bridge and six root-resource lines, so
  the repaired ACPI root-window gate was passed. Line 263 then reports
  `FERRINUX-PANIC-MODEL: pnp resource window out of model`; the required
  `FERRINUX-INIT: done, requesting orderly shutdown` marker is absent.
  `reg4096.meta` records QEMU `124` and the 180-second timeout; its SHA-256 is
  `150a659f4b531df1dc361a014f0d2742100b14d2c43b4cb343d30c365eb2a083`.
- The earlier image `08172e…` failed before PCI root-resource rendering at
  the stale ACPI flag assertions. This image gets beyond that gate, but the
  PNP gate still fails. A fresh live probe identified an IOAPIC name-length
  off-by-one in the gate; see `decoder-flags-ioapic-probe/assessment.md`.

The receipt, raw log, metadata, source identity, and image hash were inspected
before acknowledgement. The failed result remains open; the IOAPIC gate repair
and regression are staged, with fresh workspace and boot verification pending.
