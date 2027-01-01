# Failed current root-window boot job 97a405e45d44

- Job state: `failed`; launcher exit status `3` (harness timeout), QEMU exit
  `124` after 180 seconds. This is not a passing boot gate.
- Tested image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256
  `f045d85514af331a17f78186a0da148a8546f06f309d82984ef672edf0111c94`.
  This matches `dist/build-record-e820-resource-array-root-window-20270101.json`
  and the current file at inspection. The record's uncompressed payload hash
  `7c5451bbb45055906eb53a8664c155a7ffdcd405767ff22a93175df868359654` also
  matches the current `build/payload.bin`.
- Tested conditions: q35, `qemu64`, 4096 MiB, 4 CPUs, regular command line
  `console=ttyS0 panic=-1`; the initramfs is the pinned shared test fixture.
- Source identity at inspection: HEAD
  `672c58d8e406dd95c5234831537cada3e89f4307`, 35 staged Rust/tool/test
  file/object entries in `source-index.txt` (SHA-256
  `82ba1809356a750ed49159878937e5459d58fad46b1824a8a0d8a395788f85c1`),
  and no unstaged changes under `rust`, `tools`, or `tests`.
- Raw serial evidence: `reg4096.log` (200 lines, SHA-256
  `a258012e2798ac7abf40cf0ee5470a2c593b6b7e1d06a6b23ec3e8aebe0f4fdb`).
  It ends at line 199 with
  `FERRINUX-PANIC-MODEL: pci-enumeration window out of model`; line 200 is
  the QEMU timeout termination. The required
  `FERRINUX-INIT: done, requesting orderly shutdown` marker is absent.
- The candidate emitted the six expected root-window announcements, including
  the 4096 MiB high MEM window, but stopped before the first PCI device
  announcement. The pinned reference's 4096 MiB capture proceeds through the
  same root windows and then enumerates the six devices. Thus this attempt does
  not establish live PCI/root-window parity.
- `reg4096.runner`, `reg4096.meta`, `summary.txt`, and the empty launcher
  receipt are preserved beside this assessment. No remaining focused case or
  full matrix was run for this image. The earlier failed images and matrices
  remain separate historical evidence.

The failed job was inspected before acknowledgement. The earliest responsible
PCI enumeration producer must be diagnosed and repaired without weakening the
sentinel or the existing gates.
