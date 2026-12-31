# PCI setup error-response milestone

Final image `40d74d63474093ac14ecc5f45614cc5e1f9e92b2ac7c6859dcae9f2c1ef499d1`.

- The pinned reference was exercised under gdb with a forced
  `PCI_HEADER_TYPE` read error for the existing `0xf8` device. It returned
  `PCI_SETUP_RC=-5` at the real `pci_setup_device` call site. Raw output,
  script, QEMU log, and metadata are preserved here.
- The Rust regression failed before the fix with `Err(-22)` and passes after
  it with `Err(-5)`, including `hdr_type=0x7f`, multifunction set, revision
  `0xff`, and class `0xffffff`. See `before.log`, `after.log`, and
  `differential.json`.
- Workspace job `b45e41f2b551`: **2,484 passed**, zero failed and zero ignored
  across 409 result groups. The original log exactly matches the staged
  Rust/tools inputs.
- Final Q35 matrix job `f47b229325b8`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no retries. Raw logs, metadata, and
  comparisons are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`.

The production change removes only the premature `-EINVAL` returns for header
and class reads. The existing config wrapper supplies the pinned width-specific
`PCI_ERROR_RESPONSE`, allowing the pinned unknown-header `-EIO` decision to be
reached. The separate `pci=conf2` VM probe is out of model and is preserved under
`vm-conf2-out-of-model/`; it is not parity evidence.

Bridge, CardBus, IOV and other header-specific paths, other configuration-read
error variants, devt/DEVTYPE/class/device-type variables, synthetic events, and
the broader RCU/IRQ/online/SMP gates remain open.
