# PCI video fixup error milestone

Final image `4133e204376f25a212a9e1d5cadb34d6d919295d17eb7baec30e1e72ae95d9f2`.

- A combined pinned Q35 gdb probe forced the video fixup's `PCI_COMMAND` read
  and the subsequent ROM dword read. Linux entered `pci_disable_rom` after the
  command error and wrote `0xfffffffe` after the ROM error. See
  `reference-gdb.log` and its script.
- The Rust regression drives the real `pci_fixup_video` operation and observes
  the shadow-resource transition and ROM writes. Normal and command-error cases
  produce `(shadow=true, writes=[0], prints=1)`; the ROM-error case produces
  `(shadow=true, writes=[0xfffffffe], prints=1)`. Before the fix the command
  case returned early with no shadow or writes, and the ROM case skipped the
  write; see `before.log` and `after.log`.
- Final workspace job `ef63321e3abf`: **2,486 passed**, zero failed and zero
  ignored across 409 result groups. The original gzip exactly matches the
  staged Rust/tools inputs.
- Final Q35 matrix job `b33ff94ed313`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no retries. Raw logs, metadata, and
  comparisons are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`. Focused debug/release library tests and all 46 PCI integration
  tests pass. PCI Clippy is clean; the payload retains its existing lint warnings.

The production change uses the wrapper's command error response and performs the
ROM read/modify/write regardless of the ROM read result, matching
`arch/x86/pci/fixup.c` and `drivers/pci/rom.c`. Other PCI config variants,
`pcibios_allocate_dev_resources` command/ROM errors, general PCI parity, and a
Rust VM fault-injection differential remain open.
