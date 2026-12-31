# PCI legacy IDE error milestone

Final image `3e5c5bb9879ca3194a46154743d5bd42fc91405c5b7c5d76b635326d1ca99f62`.

- A controlled pinned Q35 gdb probe injected an IDE class dword through the
  normal class-read wrapper, then forced the `PCI_CLASS_PROG` byte read error.
  Linux returned `PCI_SETUP_RC=0` and emitted no legacy IDE override messages.
  The class injection is explicit; the golden device set has no IDE controller.
  See `reference-gdb.log`, its script, and `reference-qemu.log`.
- The Rust regression drives the real `pci_legacy_ide_quirks` operation. Normal
  `progif=0` produces four legacy regions and four prints; the forced-error
  case uses the wrapper's `0xff` response, skips every region and print, and
  returns `Ok(())`. Before the fix the error case returned `Err(134)`; see
  `before.log` and `after.log`.
- Final workspace job `c29070edc7c6`: **2,486 passed**, zero failed and zero
  ignored across 409 result groups. The original gzip exactly matches the
  staged Rust/tools inputs.
- Final Q35 matrix job `f15cf810493c`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no retries. Raw logs, metadata, and
  comparisons are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`. Focused debug/release library tests and all 46 PCI integration
  tests pass. PCI Clippy is clean; the payload retains its existing lint warnings.

The production change removes only the premature `PCI_CLASS_PROG` error return,
matching `drivers/pci/probe.c`. Other PCI config variants, `quirk_io_region`,
general PCI parity, and a Rust VM fault-injection differential remain open.
