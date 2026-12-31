# PCI_COMMAND decode-error milestone

Final image `adc4d57a2a9490c67e0219136c6f0b475b822f111f8cdf65876225c075f43e19`.

- The pinned Linux v7.3.9 Q35 gdb probe forced the third `PCI_COMMAND` word
  read for devfn `0xf8`, which is the `pci_read_bases` read after the separate
  `pci_intx_mask_broken` sequence. The wrapper returned `0x86` with the
  width-specific `0xffff` error response. The reference then wrote `0xfffc`
  (decode disable) and `0xffff` (restore), and returned `PCI_SETUP_RC=0`.
  See `reference-read-bases-gdb.log` and its script.
- The Rust regression drives the real `pci_read_bases` operation with Conf2
  write observation. The normal command `0x0007` control produces `0x0004` and
  `0x0007`; the forced-error case produces `0xfffc` and `0xffff`. The pre-fix
  error case recorded no writes (`[]`), preserved in `before.log`; the fixed
  debug and release focused tests pass in `after.log`, `lib-debug.log`, and
  `lib-release.log`.
- Final workspace job `0740fb64db8d`: **2,486 passed**, zero failed and zero
  ignored across 409 result groups. The original log exactly matches the
  staged Rust/tools inputs.
- Final Q35 matrix job `6c3ab71b8a7a`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no retries. Raw logs, metadata, and
  comparisons are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`. PCI Clippy is clean; the payload retains its existing lint
  warnings.

The production fix uses the config wrapper's error response instead of converting
it to zero. This covers only the bounded `pci_read_bases` `PCI_COMMAND` read-error
variant. Other configuration-read errors, header-specific paths, general PCI,
socket/sysfs, and RCU/IRQ/online/SMP parity remain open. No Rust VM fault-injection
differential or general PCI parity is claimed.

The first two disposable gdb attempts are retained as failed/neighboring probes:
they hit `pci_intx_mask_broken`, and their QEMU jobs ended through the intentional
gdb kill. They are not parity evidence.
