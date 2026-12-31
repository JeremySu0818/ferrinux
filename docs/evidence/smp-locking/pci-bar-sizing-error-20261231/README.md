# PCI BAR-sizing error-response milestone

Final image `75f8060ad2dc042321e0851fdb54ac759ec5e96084771973851f761fbf537615`.

- The pinned reference was exercised under gdb with a forced first
  `PCI_BASE_ADDRESS_0` read error for the existing `0xf8` device. It continued
  through the expected mask/restore writes and returned `PCI_SETUP_RC=0`.
  Raw output, script, QEMU log, and metadata are preserved here.
- The Rust regression failed before the fix with size `0` and passes after it
  with size `0xffffffff`. See `before.log`, `after.log`, and
  `differential.json`.
- Workspace job `c411321a515b`: **2,485 passed**, zero failed and zero ignored
  across 409 result groups. The original log exactly matches the staged
  Rust/tools inputs.
- Final Q35 matrix job `6c61cdb67d1e`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no retries. Raw logs, metadata, and
  comparisons are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`.

The production change removes the early read-error skip in `pci_size_bars` and
uses the wrapper's width-specific error response throughout mask/read/restore.
The existing `pci_size_bars` helper is public as a reusable operation; its
production caller remains `pci_read_bases`.

The separate `PCI_COMMAND` decode-error variant, other configuration-read error
variants, bridge/CardBus/IOV and other header-specific paths, and the broader
RCU/IRQ/online/SMP gates remain open.
