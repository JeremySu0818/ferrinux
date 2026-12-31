# PCI resource-allocation error milestone

Final image `44c5f8a69e2584dc987209021a516931b2dc38fa57bf2d4486f20be325a6e089`.

- A pinned Q35 gdb probe forced the e1000 pass-0 `PCI_COMMAND` read error. The
  reference still reached `pci_claim_resource` for BAR 0. See
  `reference-gdb.log` and its script.
- The Rust regression drives the real `pcibios_allocate_dev_resources` operation
  with an unclaimed MEM BAR and an enabled ROM. Normal and command-error cases
  take the pass-0 claim path, producing BAR range `(0, 0xfff)` with `UNSET` and
  ROM write `0`. The ROM-error case clears the ROM-enable flags and writes
  `0xfffffffe`. Before the fix the command case left the BAR range and `UNSET`
  unchanged, and the ROM case skipped the write; see `before.log` and `after.log`.
- Final workspace job `8fe6ce9bb5f6`: **2,486 passed**, zero failed and zero
  ignored across 409 result groups. The original gzip exactly matches the
  staged Rust/tools inputs.
- Final Q35 matrix job `08885810510c`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no retries. Raw logs, metadata, and
  comparisons are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`. Focused debug/release library tests and all 46 PCI integration
  tests pass. PCI Clippy is clean; the payload retains its existing lint warnings.

The production change uses the wrapper's command error response for pass selection
and performs the pass-0 ROM read/modify/write regardless of the ROM read result,
matching `arch/x86/pci/i386.c`. Other PCI config variants, general PCI parity, and
a Rust VM fault-injection differential remain open. The normal golden boot does
not provide a live ROM-enabled resource-allocation producer; the ROM case is a
host regression, not a claimed live-ROM differential.
