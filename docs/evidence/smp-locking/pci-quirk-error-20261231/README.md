# PCI I/O region and resource-layout milestone

Final image `5cacbff869592ada73df5aa52593c8ebd077ef7f38cffe923a6ced389c11e200`.

- The pinned configuration has `CONFIG_PCI_IOV` disabled. The resource enum therefore
  places bridge resources at index 7 and `NRES` at 11, not the previous Rust values
  13 and 17. A pinned Q35 gdb probe forced the PIIX4 ACPI region read error and
  reached `pci_claim_resource` with `nr=7`, matching the corrected layout.
- `quirk_io_region` now ignores the config-word read result like the pinned path.
  The Rust regression produces the normal `0x40..0x7f` region and the error-response
  `0xffc0..0xffff` region with I/O flags; before the fix the error case returned
  without creating a resource. The explicit layout regression checks indices 7 and
  `NRES=11`. See `before.log`, `after.log`, and `tests-debug.log`.
- Final workspace job `7be440abbf4c`: **2,487 passed**, zero failed and zero
  ignored across 409 result groups. The original gzip exactly matches the
  staged Rust/tools inputs.
- Final Q35 matrix job `7eca743643ff`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no retries. Raw logs, metadata, and
  comparisons are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`. Focused debug/release library tests and all 47 PCI integration
  tests pass. PCI Clippy is clean; the payload retains its existing lint warnings.

The production changes are limited to the no-IOV resource-index correction and the
ignored `quirk_io_region` read result. Other PCI config variants, general PCI parity,
and a Rust VM fault-injection differential remain open.
