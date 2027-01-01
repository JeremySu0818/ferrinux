# Failed IOAPIC-name payload boot job d1b945c2d4f3

- Job state: `failed`; launcher exit `3` (harness timeout), QEMU exit `124`
  after 180 seconds. This is not a passing boot or matrix gate.
- Tested image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256
  `aca5b7fca15c5dc0b3f96fc992ad1ba180b41b1e3bcfe7227393a922a6140d24`.
  The metadata and current file match. The uncompressed payload hash
  `bcb39c32cd289db96cae25a5af3c05e06e664558a8e92e54491edc5770e53950`
  matches `build/payload.bin` and the build record. An immutable copy is
  `/tmp/opencode/root-window-decoder-image-aca5b7fc.bin`.
- Tested ELF: SHA-256 `38e1f6917e094a2ba53827da7265c36135790d92715b0a157ad0aba392a9c86c`.
- Conditions: q35, `qemu64`, 4096 MiB, 4 CPUs, regular command line
  `console=ttyS0 panic=-1`, with the shared pinned initramfs.
- Source identity at inspection: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`;
  38 staged Rust/tool/test entries in `source-index.txt`, SHA-256
  `0fb5be269cce0a7b6431f943e930033cb49923130aef5318275ca4c3121b6007`;
  the current staged source index is byte-identical and there are no unstaged
  changes under `rust`, `tools`, or `tests`.
- Raw serial evidence: `reg4096.log` (SHA-256
  `932aff2d62a82308f2d268245cbbe338cc41813bb83117505fca0e5410c8f86f`).
  The ACPI root-window, IOAPIC name, and PNP checks all passed; the log also
  contains `pnp: PnP ACPI: found 4 devices`, the ACPI PM clocksource line,
  and the `00:03: ttyS0 ... is a 16550A` probe at line 308. Line 309 then
  reports `FERRINUX-PANIC-MODEL: level-6 device run out of model`; the required
  `FERRINUX-INIT: done, requesting orderly shutdown` marker is absent. The
  reference's next line, `Non-volatile memory driver v1.3`, is absent.
  `reg4096.meta` records QEMU `124` and the 180-second timeout; its SHA-256 is
  `99647e8c2f09bcc5029e615b8a5f4fbcf288642b20d426cdd11585dcd992ff82`.
- The next diagnostic must identify the exact level-6 branch after the serial
  probe, using the immutable image and current ELF symbols. No source change
  or live-parity claim is made from this failed receipt.

The receipt, raw log, metadata, source identity, and image hash were inspected
before acknowledgement. The failed result remains open; the stale six-child
census is repaired in staged source, with fresh workspace and boot verification
pending. See `../level6-tree/assessment.md`.
