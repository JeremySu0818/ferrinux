# PCI capability-read error milestone

Final image `71b7c6f7ab7a63154be5b3ea9072f9008364f0049b73eb29981b96d479fe2db6`.

- The pinned normal and forced-status Q35 gdb probes both entered
  `__pci_find_next_cap` at `pos=0x34` for the e1000 PCIe capability request;
  gdb's `finish` reported `PCI_FIND_CAP_RC=224` for both. The forced probe
  returned `0x86` with the word error response
  `0xffff` for `PCI_STATUS`; the normal control did not inject an error. See
  `reference-gdb.log` and `reference-control-gdb.log` with their scripts.
- The Rust regression drives the real `find_cap` operation through Conf2. Its
  normal chain, status-error case, and capability-pointer-error case produce
  `0x40`, `0x40`, and `0xfc`, respectively. Before the fix they produced `0x40`,
  `0`, and `0`; see `before.log` and `after.log`.
- Final workspace job `45620a075eb8`: **2,486 passed**, zero failed and zero
  ignored across 409 result groups. The original gzip exactly matches the
  staged Rust/tools inputs.
- Final Q35 matrix job `8f94a87791f3`: **20/20 DIFF-PASS**. Seven boots reached
  the model on attempt 1; `flag4096` reached it on attempt 2 after the preserved
  `tsc era pit-fail` flake. Both attempts and all final logs are under
  `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`. Focused debug/release library tests and all 46 PCI integration
  tests pass. PCI Clippy is clean; the payload retains its existing lint warnings.

The production change removes only the premature status and capability-pointer
read-error returns. The config wrapper's width-specific error response now drives
the pinned capability walk, including the `0xff` pointer case. Other PCI config
read/write variants, header-specific paths, general PCI parity, and a Rust VM
fault-injection differential remain open.
