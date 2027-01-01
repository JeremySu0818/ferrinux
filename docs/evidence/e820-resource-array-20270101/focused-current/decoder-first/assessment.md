# Failed decoder payload boot job d49b2ce034f0

- Job state: `failed`; launcher exit `3` (harness timeout), QEMU exit `124`
  after 180 seconds. This is not a passing boot gate.
- Tested image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256
  `08172e203197a15b1384c6b0522de46a35c8d0503ff2bb997f54de74e5ab1f3b`.
  The metadata and current file match. The uncompressed payload hash
  `4f8c6b5ca7c97a7f901ed94ad35849e5fe832952b9ad6b032117b1d7b3cd0e87`
  matches `build/payload.bin` and the build record. An immutable copy for
  further diagnosis is `/tmp/opencode/root-window-decoder-image-08172e.bin`.
- Conditions: q35, `qemu64`, 4096 MiB, 4 CPUs, regular command line
  `console=ttyS0 panic=-1`, with the shared pinned initramfs.
- Source identity at inspection: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`;
  38 staged Rust/tool/test entries in `source-index.txt`, SHA-256
  `fb1fd895d68051495f656a20aa19917e6403c466ca196fee4d75a088a0e798c9`;
  the current staged source index is byte-identical and there are no unstaged
  changes under `rust`, `tools`, or `tests`.
- Raw serial evidence: `reg4096.log` (SHA-256
  `ca3ed539df0c300d9e19b66fada91bcc1e1c55ee1373bb9075dc005690c59522`).
  Line 193 reports `FERRINUX-PANIC-MODEL: acpi/pci-root window out of model`;
  the required `FERRINUX-INIT: done, requesting orderly shutdown` marker is
  absent. The log ends before the PCI host-bridge/root-resource rendering.
  `reg4096.meta` records QEMU `124` and the 180-second timeout; its SHA-256 is
  `fb436620b6d9dd0d02263d5d27dbb555d96930f695e11964622ddf927f0248ce`.
- The corrected ACPI producers now set `IORESOURCE_IO_16BIT_ADDR` on the
  root IO windows and `IORESOURCE_MEM_WRITEABLE` on the root memory windows.
  Five earlier assertions in `mb36f_acpi_window` still expect the old flag
  sets (`WANT_FIXED` and the dynamic-window check). This is the earliest
  responsible stale gate to repair; the later PNP census already uses the
  corrected flags. The failed job does not establish live parity or close any
  matrix gate.

The receipt, raw log, metadata, source identity, and image hash were inspected
before acknowledgement. The failed result remains open; repair the stale gate,
rerun the affected and full workspace gates, then build and boot a fresh image.
